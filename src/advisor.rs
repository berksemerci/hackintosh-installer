// SPDX-License-Identifier: GPL-3.0-only
use crate::{Result, Value, analyze_profile, graphics::Version};
use serde_json::json;

pub const SYSTEMS: [(&str, &str); 9] = [
    ("Tahoe", "26.0"),
    ("Sequoia", "15.0"),
    ("Sonoma", "14.0"),
    ("Ventura", "13.0"),
    ("Monterey", "12.1"),
    ("Big Sur", "11.4"),
    ("Catalina", "10.15.7"),
    ("Mojave", "10.14.6"),
    ("High Sierra", "10.13.6"),
];

pub fn items(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], Vec::as_slice)
}
fn assess(p: &Value) -> (&'static str, &'static str) {
    let cpu = &p["compatibility"]["cpu"];
    let gpus = items(&p["graphics"]);
    if matches!(
        cpu["status"].as_str(),
        Some("below_minimum" | "above_maximum")
    ) {
        return (
            "blocked",
            crate::lang::pick(
                "İşlemci bu sürümün destek aralığı dışında.",
                "This macOS release is outside the supported CPU range.",
            ),
        );
    }
    if !gpus.iter().any(|g| g["status"] == "candidate") {
        if gpus.is_empty()
            || gpus
                .iter()
                .any(|g| g["status"] == "unknown" || g["status"] == "review")
        {
            return (
                "unknown",
                crate::lang::pick(
                    "Desteklenen bir grafik birimi doğrulanamadı.",
                    "No supported graphics device could be confirmed.",
                ),
            );
        }
        return if gpus.iter().any(|g| g["status"] == "below_minimum") {
            (
                "blocked",
                crate::lang::pick(
                    "Ekran kartı daha yeni bir macOS sürümü gerektiriyor.",
                    "The GPU requires a newer macOS release.",
                ),
            )
        } else {
            (
                "blocked",
                crate::lang::pick(
                    "Hiçbir grafik birimi için hızlandırma desteği yok.",
                    "No detected GPU supports acceleration.",
                ),
            )
        };
    }
    if p["platform"]["smbios"]["status"] == "target_mismatch" {
        return (
            "blocked",
            crate::lang::pick(
                "Seçilen Mac modeli bu sürümü desteklemiyor.",
                "The selected Mac model does not support this version.",
            ),
        );
    }
    if cpu["status"] == "unknown" || p["platform"]["smbios"]["model"].is_null() {
        return (
            "unknown",
            crate::lang::pick(
                "İşlemci veya Mac modeli elle doğrulanmalı.",
                "Verify the CPU or Mac model manually.",
            ),
        );
    }
    let storage = &p["compatibility"]["storage"];
    if items(&storage["controllers"])
        .iter()
        .any(|d| d["status"] == "risk")
        || (!items(&storage["disks"]).is_empty()
            && items(&storage["disks"])
                .iter()
                .all(|d| d["status"] == "risk"))
    {
        return (
            "unknown",
            crate::lang::pick(
                "Depolama riski giderilmeden kurulum hedefi seçilemez.",
                "Resolve storage risks before choosing an installation target.",
            ),
        );
    }
    if p["target_macos"]
        .as_str()
        .is_some_and(|s| s.starts_with("26."))
    {
        return (
            "review",
            crate::lang::pick(
                "Tahoe için kext ve platform desteğini ayrıca doğrulayın.",
                "Verify kext and platform support for Tahoe separately.",
            ),
        );
    }
    if cpu["status"] == "patch_required" {
        return (
            "conditional",
            crate::lang::pick(
                "AMD çekirdek yamaları ve USB haritası gerekiyor.",
                "AMD kernel patches and USB mapping are required.",
            ),
        );
    }
    if cpu["status"] == "review" {
        return (
            "conditional",
            crate::lang::pick(
                "İşlemci ayarları ve grafik çıkışı doğrulanmalı.",
                "Verify CPU settings and display output.",
            ),
        );
    }
    (
        "candidate",
        crate::lang::pick(
            "İşlemci, grafik ve SMBIOS kuralları eşleşiyor.",
            "CPU, graphics and SMBIOS rules match.",
        ),
    )
}

fn findings(plan: &Value) -> Vec<Value> {
    let mut out = vec![];
    let mut add = |level: &str, part: &str, reason: &str, action: &str| {
        out.push(json!({"level":level,"part":part,"reason":reason,"action":action}))
    };
    let gpus = items(&plan["graphics"]);
    let alternative = gpus.iter().any(|g| g["status"] == "candidate");
    let desktop = plan["platform"]["chassis"] == "desktop";
    for g in gpus {
        let part = g["name"]
            .as_str()
            .or(g["id"].as_str())
            .unwrap_or(crate::lang::pick("Grafik", "Graphics"));
        let reason = g["note"].as_str().unwrap_or_default();
        match g["status"].as_str() {
            Some("unsupported") => add(
                if alternative { "review" } else { "block" },
                part,
                reason,
                if alternative {
                    crate::lang::pick(
                        "Monitörü desteklenen GPU çıkışına bağlayın. Kullanılmayan GPU için ACPI ayarlarını inceleyin.",
                        "Connect the monitor to a supported GPU. Review ACPI settings for the unused GPU.",
                    )
                } else if desktop {
                    crate::lang::pick(
                        "Sürüm değiştirmek bu kartı desteklenir hâle getirmez. RX 6600 (1002:73ff, macOS 12.1+) gibi destekli bir kartı ve monitör bağlantısını değerlendirin.",
                        "Changing macOS versions will not enable this GPU. Use a supported graphics card.",
                    )
                } else {
                    crate::lang::pick(
                        "Dahili ekranın bağlı olduğu GPU’yu doğrulayın. Desteklenen bir çıkış yoksa bu cihazda hızlandırmalı kurulum önermiyoruz.",
                        "Check which GPU drives the internal display. Without a supported output, accelerated graphics may be unavailable.",
                    )
                },
            ),
            Some("below_minimum") => add(
                if alternative { "review" } else { "block" },
                part,
                reason,
                &crate::local_format!(
                    "En az macOS {} seçin.",
                    "Choose macOS {} or later.",
                    g["minimum_macos"].as_str().unwrap_or("?")
                ),
            ),
            Some("candidate") => {}
            _ => add(
                "review",
                part,
                reason,
                crate::lang::pick(
                    "PCI kimliğini ve kartın tam modelini Dortania GPU tablosuyla karşılaştırın.",
                    "Compare the PCI ID and exact model with the Dortania GPU guide.",
                ),
            ),
        }
    }
    if gpus.is_empty() {
        add(
            "review",
            crate::lang::pick("Grafik", "Graphics"),
            crate::lang::pick("Ekran kartı algılanamadı.", "No graphics adapter detected."),
            crate::lang::pick(
                "Aygıtları işletim sisteminde kontrol edip yeniden tarayın.",
                "Check the devices in your operating system and scan again.",
            ),
        );
    }
    let c = &plan["compatibility"];
    let cpu = &c["cpu"];
    match cpu["status"].as_str() {
        Some("patch_required") => add(
            "review",
            crate::lang::pick("AMD işlemci", "AMD processor"),
            crate::lang::pick(
                "OpenCore tek başına AMD çekirdeğini yapılandırmaz.",
                "OpenCore alone does not configure the AMD kernel.",
            ),
            crate::lang::pick(
                "AMD Vanilla yamalarını fiziksel çekirdek sayısına ve hedef macOS sürümüne göre uygulayın.",
                "Adjust AMD Vanilla patches to your physical core count and target macOS version.",
            ),
        ),
        Some("above_maximum" | "below_minimum") => add(
            "block",
            crate::lang::pick("İşlemci", "Processor"),
            cpu["note"].as_str().unwrap_or_default(),
            crate::lang::pick(
                "Sürüm tablosunda işlemci sınırları içindeki bir hedefi seçin.",
                "Choose a version within the CPU support range.",
            ),
        ),
        Some("review" | "unknown") => add(
            "review",
            crate::lang::pick("İşlemci", "Processor"),
            cpu["model"].as_str().unwrap_or(crate::lang::pick(
                "İşlemci belirlenemedi",
                "Unknown processor",
            )),
            cpu["note"].as_str().unwrap_or_default(),
        ),
        _ => (),
    }
    if plan["platform"]["smbios"]["model"].is_null() {
        add(
            "review",
            "SMBIOS",
            if plan["platform"]["smbios"]["status"] == "target_mismatch" {
                crate::lang::pick(
                    "Aday Mac modeli hedef sürümü desteklemiyor.",
                    "The proposed Mac model does not support this version.",
                )
            } else {
                crate::lang::pick(
                    "Otomatik Mac modeli seçilemedi.",
                    "No automatic Mac model match.",
                )
            },
            crate::lang::pick(
                "Grafik ve işlemci eşleşmesini kontrol edin. PlatformInfo kimliklerini tamamlamadan taslağı kullanmayın.",
                "Check the graphics and CPU pairing. Complete PlatformInfo identifiers before using the draft.",
            ),
        );
    }
    for key in ["controllers", "disks"] {
        for d in items(&c["storage"][key]) {
            if d["status"] == "risk" || d["status"] == "review" {
                add(
                    "review",
                    d["model"]
                        .as_str()
                        .unwrap_or(crate::lang::pick("Depolama", "Storage")),
                    crate::lang::pick("Depolama denetimi gerekiyor.", "Storage needs review."),
                    d["note"].as_str().unwrap_or_default(),
                );
            }
        }
    }
    for key in ["wifi", "ethernet"] {
        for d in items(&c[key]) {
            add(
                if d["kext"].is_null() {
                    "review"
                } else {
                    "info"
                },
                d["model"]
                    .as_str()
                    .unwrap_or(crate::lang::pick("Ağ", "Network")),
                &crate::local_format!(
                    "Sürücü seçimi · {}",
                    "Driver choice · {}",
                    d["kext"].as_str().unwrap_or(crate::lang::pick(
                        "Otomatik eşleşme yok",
                        "No automatic match"
                    ))
                ),
                d["note"].as_str().unwrap_or_default(),
            );
        }
    }
    out.sort_by_key(|d| match d["level"].as_str() {
        Some("block") => 0,
        Some("review") => 1,
        _ => 2,
    });
    out
}

pub fn advice(hw: &Value, plan: &Value) -> Result<Value> {
    let mut versions = Vec::new();
    let mut best = None;
    for (name, version) in SYSTEMS {
        let target = analyze_profile(hw, Some(Version::parse(version)?))?;
        let (status, reason) = assess(&target);
        if best.is_none() && matches!(status, "candidate" | "conditional") {
            best = Some(version);
        }
        versions.push(json!({"name":name,"version":version,"status":status,"reason":reason,"model":target["platform"]["smbios"]["model"]}));
    }
    let (status, reason) = assess(plan);
    Ok(
        json!({"recommended":best,"versions":versions,"findings":findings(plan),"status":status,"reason":reason}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample(gpu: &str) -> Value {
        json!({"cpu":"Intel Core i7-9700K","chassis_type":3,"board":"Z390","pci":[{"class":"0300","id":gpu}]})
    }
    #[test]
    fn version_matrix() {
        let mut hw = sample("1002:73ff");
        let p = crate::evaluate(&hw, None).unwrap();
        assert_eq!(p["advice"]["recommended"], "15.0");
        assert_eq!(p["advice"]["versions"][5]["status"], "blocked");
        hw["cpu"] = json!("Intel Core i7-7700");
        assert_eq!(
            crate::evaluate(&hw, None).unwrap()["advice"]["recommended"],
            "13.0"
        );
    }
    #[test]
    fn no_false_recommendation() {
        for gpu in ["8086:4680", "10de:2d05", "abcd:0000"] {
            assert!(
                crate::evaluate(&sample(gpu), None).unwrap()["advice"]["recommended"].is_null()
            );
        }
        let mut hw = sample("1002:73ff");
        hw["disks"] = json!(["Samsung PM981"]);
        assert!(crate::evaluate(&hw, None).unwrap()["advice"]["recommended"].is_null());
    }
    #[test]
    fn mixed_graphics() {
        let mut hw = sample("10de:2d05");
        hw["pci"]
            .as_array_mut()
            .unwrap()
            .push(json!({"id":"1002:73ff","class":"0300"}));
        let p = crate::evaluate(&hw, None).unwrap();
        assert_eq!(p["advice"]["recommended"], "15.0");
        assert_eq!(p["advice"]["findings"][0]["level"], "review");
    }
}
