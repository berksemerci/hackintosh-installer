// SPDX-License-Identifier: GPL-3.0-only
use crate::{Result, graphics::Version};
use serde_json::{Value, json};

fn finding(model: &str, status: &str, note: &str) -> Value {
    json!({"model":model,"status":status,"note":note})
}

fn cpu(model: &str, target: Option<Version>) -> Value {
    let upper = model.to_ascii_uppercase();
    if upper.contains("AMD") && (upper.contains("RYZEN") || upper.contains("THREADRIPPER")) {
        return finding(
            model,
            "patch_required",
            crate::lang::pick(
                "AMD Vanilla çekirdek yamalarını işlemci ailesi, fiziksel çekirdek sayısı ve macOS sürümüne göre doğrulayın.",
                "Check AMD Vanilla kernel patches against CPU family, core count and macOS version.",
            ),
        );
    }
    let unknown = finding(
        model,
        "unknown",
        crate::lang::pick(
            "İşlemci ailesi elle doğrulanmalı.",
            "Verify the CPU family manually.",
        ),
    );
    if !upper.contains("INTEL") {
        return unknown;
    }
    let Some(sku) = upper.split_whitespace().find_map(|w| {
        ["I3-", "I5-", "I7-", "I9-"]
            .iter()
            .find_map(|p| w.strip_prefix(p))
    }) else {
        return unknown;
    };
    let digits = sku.bytes().take_while(u8::is_ascii_digit).count();
    let generation = match digits {
        4 if !sku.starts_with('1') => &sku[..1],
        4 | 5 if sku.starts_with('1') => &sku[..2],
        _ => return unknown,
    };
    let mut row = match generation {
        "2" | "3" if target.is_some_and(|v| v.major() >= 13) => finding(
            model,
            "above_maximum",
            crate::lang::pick(
                "Bu Core nesli için standart işlemci desteği Monterey ile sınırlı.",
                "Standard CPU support for this generation ends with Monterey.",
            ),
        ),
        "2" | "3" => finding(
            model,
            "review",
            crate::lang::pick(
                "Sandy/Ivy Bridge için iGPU desteğini ve Monterey üst sınırını kontrol edin.",
                "Check Sandy/Ivy Bridge iGPU support and the Monterey limit.",
            ),
        ),
        "4" | "5" | "6" | "7" | "8" | "9" => finding(
            model,
            "candidate",
            crate::lang::pick(
                "Intel Core için masaüstü veya mobil platform kılavuzunu ve iGPU desteğini doğrulayın.",
                "Use the Intel Core guide for your desktop or mobile platform.",
            ),
        ),
        "10" if digits == 5
            && matches!(&sku[digits..], "" | "K" | "KF" | "F" | "T" | "H" | "HK") =>
        {
            let min = Version::parse("10.15.4").unwrap();
            let mut r = finding(
                model,
                if target.is_some_and(|v| v < min) {
                    "below_minimum"
                } else {
                    "candidate"
                },
                crate::lang::pick(
                    "Comet Lake S/H için en az macOS 10.15.4 gerekir.",
                    "Comet Lake S/H requires macOS 10.15.4 or later.",
                ),
            );
            r["minimum_macos"] = json!(min.label());
            r
        }
        "10" => finding(
            model,
            "review",
            crate::lang::pick(
                "Mobil işlemci için Ice Lake ve Comet Lake ayrımını doğrulayın.",
                "Confirm whether the mobile CPU is Ice Lake or Comet Lake.",
            ),
        ),
        "11" | "12" | "13" | "14" => finding(
            model,
            "review",
            crate::lang::pick(
                "Intel Core 11–14 için CPUID yapılandırması ve ayrı GPU desteğini kontrol edin. Yerleşik grafik desteğini varsaymayın.",
                "Intel Core generations 11–14 require CPUID settings and supported discrete graphics.",
            ),
        ),
        _ => return unknown,
    };
    row["generation"] = json!(generation);
    row
}

fn board(model: &str) -> Value {
    let upper = model.to_ascii_uppercase();
    for word in upper.split(|c: char| !c.is_ascii_alphanumeric()) {
        for chip in [
            "B550", "A520", "Z390", "H370", "B360", "H310", "B460", "H470", "Z490", "B660", "Z690",
            "H610", "H670", "B760", "Z790", "H770", "X570", "B450", "X470",
        ] {
            if !word
                .strip_prefix(chip)
                .is_some_and(|s| matches!(s, "" | "M" | "I" | "ITX" | "MPLUS"))
            {
                continue;
            }
            let note = match chip {
                "B550" | "A520" => crate::lang::pick(
                    "ACPI tablolarında işlemci tanımlarını ve SSDT-CPUR gereksinimini kontrol edin.",
                    "Check ACPI processor definitions and the need for SSDT-CPUR.",
                ),
                "Z390" | "H370" | "B360" | "H310" => crate::lang::pick(
                    "NVRAM ve SSDT-PMC gereksinimini gerçek yonga setine göre kontrol edin.",
                    "Verify NVRAM and SSDT-PMC requirements for the actual chipset.",
                ),
                "B460" | "H470" | "Z490" => crate::lang::pick(
                    "USB denetleyicilerini ve port haritasını doğrulayın.",
                    "Check USB controllers and port mapping.",
                ),
                "X570" | "B450" | "X470" => crate::lang::pick(
                    "AMD platformu için ACPI tablolarını ve USB haritasını doğrulayın.",
                    "Review ACPI tables and USB mapping for AMD.",
                ),
                _ => crate::lang::pick(
                    "Intel 600/700 serisinde işlemci, ACPI, USB ve ağ denetleyicilerini ayrı doğrulayın.",
                    "Check CPU, ACPI, USB and networking for Intel 600/700 series boards.",
                ),
            };
            let mut r = finding(model, "review", note);
            r["chipset_hint"] = json!(chip);
            return r;
        }
    }
    finding(
        model,
        "unknown",
        crate::lang::pick(
            "Anakart adından yonga seti belirlenemedi.",
            "Could not determine the chipset from the board name.",
        ),
    )
}

fn disk(model: &str) -> Value {
    let key: String = model
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_uppercase())
        .collect();
    let (status, note) = if ["PM981", "PM991", "MICRON2200S", "PC711", "OPTANE"]
        .iter()
        .any(|s| key.contains(s))
    {
        (
            "risk",
            crate::lang::pick(
                "Bu disk ailesinde açılış sorunları görülebilir. Başka bir kurulum diski değerlendirin.",
                "This drive family may cause boot issues. Consider another installation drive.",
            ),
        )
    } else if key.contains("970EVOPLUS") {
        (
            "review",
            crate::lang::pick(
                "Samsung 970 EVO Plus firmware sürümünü üreticinin destek bilgileriyle karşılaştırın.",
                "Compare Samsung 970 EVO Plus firmware with the manufacturer’s support information.",
            ),
        )
    } else if key.contains("INTEL") && key.contains("600P") {
        (
            "risk",
            crate::lang::pick(
                "Intel 600p için NVMe kararlılık sorunlarını inceleyin.",
                "Review NVMe stability issues for Intel 600p.",
            ),
        )
    } else {
        (
            "unknown",
            crate::lang::pick(
                "Disk modeli ve firmware uyumluluğu ayrıca doğrulanmalı.",
                "Verify drive model and firmware compatibility separately.",
            ),
        )
    };
    finding(model, status, note)
}

pub fn assess(hw: &Value, target: Option<Version>) -> Result<Value> {
    let db: Value = serde_json::from_str(include_str!("../network.json"))?;
    let mut ethernet = vec![];
    let mut wifi = vec![];
    let mut controllers = vec![];
    for dev in hw["pci"].as_array().ok_or("PCI")? {
        let id = dev["id"].as_str().ok_or("PCI ID")?.to_ascii_lowercase();
        let class = dev["class"]
            .as_str()
            .ok_or("PCI class")?
            .to_ascii_lowercase();
        if let Some(rows) = db[&class].as_array() {
            let rule = rows
                .iter()
                .find(|r| r["ids"].as_array().unwrap().iter().any(|v| v == &id));
            let mut r = if let Some(rule) = rule {
                let kext = rule["kext"].as_str();
                let note = match (rule["model"].as_str(), kext) {
                    (Some("I225-V"), _) if target.is_some_and(|v| v.major() >= 13) => {
                        crate::lang::pick(
                            "macOS 13+ DriverKit sürücüsü için VT-d gereksinimini kontrol edin.",
                            "Review VT-d requirements for the macOS 13+ DriverKit driver.",
                        )
                    }
                    (_, Some("itlwm")) => crate::lang::pick(
                        "HeliPort gerekir. AirportItlwm ile birlikte yüklemeyin. Sürüm ve alt modeli doğrulayın.",
                        "Requires HeliPort. Do not use with AirportItlwm. Check the version and exact model.",
                    ),
                    (_, Some("IntelMausi")) => crate::lang::pick(
                        "IntelMausi için kart revizyonunu ve VT-d yapılandırmasını doğrulayın.",
                        "Check card revision and VT-d configuration for IntelMausi.",
                    ),
                    _ => rule[crate::lang::pick("note", "note_en")].as_str().unwrap(),
                };
                let mut r = finding(
                    rule["model"].as_str().unwrap(),
                    if kext.is_some() {
                        "candidate"
                    } else {
                        "review"
                    },
                    note,
                );
                r["kext"] = json!(kext);
                r
            } else {
                finding(
                    &id,
                    "unknown",
                    crate::lang::pick(
                        "Ağ denetleyicisi için sürücü elle doğrulanmalı.",
                        "Verify the network controller driver manually.",
                    ),
                )
            };
            r["id"] = json!(id);
            if class == "0200" {
                ethernet.push(r)
            } else {
                wifi.push(r)
            }
        } else if class.starts_with("01") {
            let mut r = match class.as_str() {
                "0104" => finding(
                    "RAID",
                    "risk",
                    crate::lang::pick(
                        "RAID/RST altında disk görünmeyebilir. Mevcut sistemin açılışını etkileyebilecek BIOS değişikliklerinden önce yedek alın.",
                        "RAID/RST may hide the disk. Back up the current installation before changing storage mode.",
                    ),
                ),
                "0106" => finding(
                    "SATA",
                    "review",
                    crate::lang::pick(
                        "BIOS içinde AHCI modunu doğrulayın.",
                        "Verify AHCI mode in BIOS.",
                    ),
                ),
                "0108" => finding(
                    "NVM",
                    "review",
                    crate::lang::pick(
                        "NVMe disk modeli ve firmware sürümünü doğrulayın.",
                        "Verify the NVMe drive model and firmware.",
                    ),
                ),
                _ => finding(
                    &id,
                    "unknown",
                    crate::lang::pick(
                        "Depolama denetleyicisi elle kontrol edilmeli.",
                        "Review the storage controller manually.",
                    ),
                ),
            };
            r["id"] = json!(id);
            controllers.push(r)
        }
    }
    let disks = hw["disks"].as_array().map(|a| {
        a.iter()
            .filter_map(Value::as_str)
            .map(disk)
            .collect::<Vec<_>>()
    });
    Ok(
        json!({"cpu":cpu(hw["cpu"].as_str().unwrap_or(""),target),"motherboard":board(hw["board"].as_str().unwrap_or("")),"ethernet":ethernet,"wifi":wifi,"storage":{"controllers":controllers,"disks":disks}}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{evaluate, scan_linux};
    use std::{collections::HashSet, path::Path};

    #[test]
    fn processor_limits() {
        for (sku, v, status) in [
            ("i7-3770", "12.7", "review"),
            ("i7-3770", "13.0", "above_maximum"),
            ("i5-10400F", "10.15.3", "below_minimum"),
            ("i5-10400F", "10.15.4", "candidate"),
            ("i7-10510U", "10.15.3", "review"),
            ("i7-1065G7", "11.0", "review"),
            ("i5-14500", "14.0", "review"),
            ("Ultra 7 155H", "14.0", "unknown"),
        ] {
            assert_eq!(
                cpu(
                    &format!("Intel(R) Core(TM) {sku}"),
                    Some(Version::parse(v).unwrap())
                )["status"],
                status,
                "{sku}"
            );
        }
        assert_eq!(cpu("AMD Ryzen 5 5600X", None)["status"], "patch_required");
    }

    #[test]
    fn board_token_boundaries() {
        for (model, chip) in [
            ("B760M GAMING X AX DDR4", "B760"),
            ("ROG STRIX B550-F GAMING", "B550"),
            ("Pro z390-a", "Z390"),
            ("A520I AC", "A520"),
        ] {
            assert_eq!(board(model)["chipset_hint"], chip);
        }
        for model in ["", "B5500", "OEMZ390", "X5700"] {
            assert_eq!(board(model)["status"], "unknown");
        }
    }

    #[test]
    fn storage_risk_and_unknown() {
        for model in [
            "PM991",
            "SK hynix PC711",
            "Micron_2200S",
            "Intel Optane",
            "Intel 600p",
        ] {
            assert_eq!(disk(model)["status"], "risk");
        }
        assert_eq!(disk("Samsung SSD 970 EVO Plus 1TB")["status"], "review");
        assert_eq!(disk("Samsung SSD 970 EVO")["status"], "unknown");
        let hw = json!({"pci":[{"class":"0104","id":"8086:0000"},{"class":"0106","id":"8086:0001"},{"class":"0108","id":"144d:0001"}]});
        let storage = &assess(&hw, None).unwrap()["storage"];
        assert!(storage["disks"].is_null());
        assert_eq!(storage["controllers"][0]["status"], "risk");
        assert_eq!(storage["controllers"][1]["model"], "SATA");
        assert_eq!(storage["controllers"][2]["model"], "NVM");
    }

    #[test]
    fn linux_disk_and_dmi() {
        let hw = scan_linux(Path::new("tests/linux")).unwrap();
        let c = assess(&hw, None).unwrap();
        assert_eq!(c["storage"]["disks"][0]["status"], "risk");
        assert_eq!(c["motherboard"]["chipset_hint"], "B550");
        assert_eq!(c["ethernet"][0]["kext"], "LucyRTL8125Ethernet");
    }

    #[test]
    fn all_network_entries_are_unique_and_resolvable() {
        let db: Value = serde_json::from_str(include_str!("../network.json")).unwrap();
        let mut seen = HashSet::new();
        for (class, key) in [("0200", "ethernet"), ("0280", "wifi")] {
            for rule in db[class].as_array().unwrap() {
                for id in rule["ids"].as_array().unwrap() {
                    assert!(seen.insert(id.as_str().unwrap()));
                    let p = evaluate(&json!({"pci":[{"id":id,"class":class}]}), None).unwrap();
                    let result = &p["compatibility"][key][0];
                    assert_eq!(result["model"], rule["model"]);
                    if let Some(k) = rule["kext"].as_str() {
                        assert!(
                            p["packages"][k]["url"]
                                .as_str()
                                .unwrap()
                                .starts_with("https://github.com/")
                        );
                    } else {
                        assert_eq!(p["packages"].as_object().unwrap().len(), 3);
                    }
                }
            }
        }
    }

    #[test]
    fn network_class_and_version_guards() {
        let hw = json!({"pci":[{"id":"8086:2725","class":"0200"},{"id":"8086:15b8","class":"0280"},{"id":"8086:15F3","class":"0200"}]});
        let p = evaluate(&hw, Some(Version::parse("13.0").unwrap())).unwrap();
        assert_eq!(p["packages"].as_object().unwrap().len(), 3);
        assert_eq!(p["compatibility"]["wifi"][0]["status"], "unknown");
        assert!(
            p["compatibility"]["ethernet"][1]["note"]
                .as_str()
                .unwrap()
                .contains("DriverKit")
        );
    }

    #[test]
    fn mixed_network_packages() {
        let hw = json!({"pci":[{"id":"8086:2725","class":"0280"},{"id":"8086:15b8","class":"0200"},{"id":"8086:153b","class":"0200"}]});
        let p = evaluate(&hw, None).unwrap();
        assert_eq!(p["packages"].as_object().unwrap().len(), 5);
        assert!(p["packages"]["IntelMausi"].is_object());
        assert!(p["packages"]["itlwm"].is_object());
        assert_eq!(p["boot_ready"], false);
    }
}
