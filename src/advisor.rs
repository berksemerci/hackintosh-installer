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
        return ("blocked", "İşlemci bu sürümün destek aralığı dışında.");
    }
    if !gpus.iter().any(|g| g["status"] == "candidate") {
        if gpus.is_empty()
            || gpus
                .iter()
                .any(|g| g["status"] == "unknown" || g["status"] == "review")
        {
            return ("unknown", "Desteklenen bir grafik birimi doğrulanamadı.");
        }
        return if gpus.iter().any(|g| g["status"] == "below_minimum") {
            (
                "blocked",
                "Ekran kartı daha yeni bir macOS sürümü gerektiriyor.",
            )
        } else {
            (
                "blocked",
                "Hiçbir grafik birimi için hızlandırma desteği yok.",
            )
        };
    }
    if p["platform"]["smbios"]["status"] == "target_mismatch" {
        return ("blocked", "Seçilen Mac modeli bu sürümü desteklemiyor.");
    }
    if cpu["status"] == "unknown" || p["platform"]["smbios"]["model"].is_null() {
        return ("unknown", "İşlemci veya Mac modeli elle doğrulanmalı.");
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
            "Depolama riski giderilmeden kurulum hedefi seçilemez.",
        );
    }
    if p["target_macos"]
        .as_str()
        .is_some_and(|s| s.starts_with("26."))
    {
        return (
            "review",
            "Tahoe için kext ve platform desteğini ayrıca doğrulayın.",
        );
    }
    if cpu["status"] == "patch_required" {
        return (
            "conditional",
            "AMD çekirdek yamaları ve USB haritası gerekiyor.",
        );
    }
    if cpu["status"] == "review" {
        return (
            "conditional",
            "İşlemci ayarları ve grafik çıkışı doğrulanmalı.",
        );
    }
    (
        "candidate",
        "İşlemci, grafik ve SMBIOS kuralları eşleşiyor.",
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
        let part = g["name"].as_str().or(g["id"].as_str()).unwrap_or("Grafik");
        let reason = g["note"].as_str().unwrap_or_default();
        match g["status"].as_str() {
            Some("unsupported") => add(
                if alternative { "review" } else { "block" },
                part,
                reason,
                if alternative {
                    "Monitörü desteklenen GPU çıkışına bağlayın. Kullanılmayan GPU için ACPI ayarlarını inceleyin."
                } else if desktop {
                    "Sürüm değiştirmek bu kartı desteklenir hâle getirmez. RX 6600 (1002:73ff, macOS 12.1+) gibi destekli bir kartı ve monitör bağlantısını değerlendirin."
                } else {
                    "Dahili ekranın bağlı olduğu GPU’yu doğrulayın. Desteklenen bir çıkış yoksa bu cihazda hızlandırmalı kurulum önermiyoruz."
                },
            ),
            Some("below_minimum") => add(
                if alternative { "review" } else { "block" },
                part,
                reason,
                &format!(
                    "En az macOS {} seçin.",
                    g["minimum_macos"].as_str().unwrap_or("?")
                ),
            ),
            Some("candidate") => {}
            _ => add(
                "review",
                part,
                reason,
                "PCI kimliğini ve kartın tam modelini Dortania GPU tablosuyla karşılaştırın.",
            ),
        }
    }
    if gpus.is_empty() {
        add(
            "review",
            "Grafik",
            "Ekran kartı algılanamadı.",
            "Aygıtları işletim sisteminde kontrol edip yeniden tarayın.",
        );
    }
    let c = &plan["compatibility"];
    let cpu = &c["cpu"];
    match cpu["status"].as_str() {
        Some("patch_required") => add(
            "review",
            "AMD işlemci",
            "OpenCore tek başına AMD çekirdeğini yapılandırmaz.",
            "AMD Vanilla yamalarını fiziksel çekirdek sayısına ve hedef macOS sürümüne göre uygulayın.",
        ),
        Some("above_maximum" | "below_minimum") => add(
            "block",
            "İşlemci",
            cpu["note"].as_str().unwrap_or_default(),
            "Sürüm tablosunda işlemci sınırları içindeki bir hedefi seçin.",
        ),
        Some("review" | "unknown") => add(
            "review",
            "İşlemci",
            cpu["model"].as_str().unwrap_or("İşlemci belirlenemedi"),
            cpu["note"].as_str().unwrap_or_default(),
        ),
        _ => (),
    }
    if plan["platform"]["smbios"]["model"].is_null() {
        add(
            "review",
            "SMBIOS",
            if plan["platform"]["smbios"]["status"] == "target_mismatch" {
                "Aday Mac modeli hedef sürümü desteklemiyor."
            } else {
                "Otomatik Mac modeli seçilemedi."
            },
            "Grafik ve işlemci eşleşmesini kontrol edin. PlatformInfo kimliklerini tamamlamadan taslağı kullanmayın.",
        );
    }
    for key in ["controllers", "disks"] {
        for d in items(&c["storage"][key]) {
            if d["status"] == "risk" || d["status"] == "review" {
                add(
                    "review",
                    d["model"].as_str().unwrap_or("Depolama"),
                    "Depolama denetimi gerekiyor.",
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
                d["model"].as_str().unwrap_or("Ağ"),
                &format!(
                    "Sürücü seçimi · {}",
                    d["kext"].as_str().unwrap_or("Otomatik eşleşme yok")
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
