// SPDX-License-Identifier: GPL-3.0-only
use crate::{Path, Result, Value, fs, graphics::Version};
use serde_json::json;
use std::{
    io::{Cursor, Read},
    process::Command,
};
const ALT: &str = "SSDT-PLUG-ALT.aml";

// The chassis codes come from SMBIOS Type 3, exposed by CIM and Linux DMI.
pub fn plan(
    hw: &Value,
    compat: &Value,
    graphics: &[Value],
    target: Option<Version>,
) -> Result<Value> {
    let chassis = match hw["chassis_type"].as_u64() {
        Some(3..=7 | 13 | 15 | 16 | 35 | 36) => "desktop",
        Some(8..=10 | 14 | 30..=32) => "laptop",
        _ => "unknown",
    };
    let desktop = chassis == "desktop";
    let laptop = chassis == "laptop";
    let cpu = hw["cpu"].as_str().unwrap_or("").to_ascii_uppercase();
    let generation = compat["cpu"]["generation"]
        .as_str()
        .and_then(|s| s.parse::<u8>().ok())
        .unwrap_or(0);
    let amd = compat["cpu"]["status"] == "patch_required"
        && cpu.contains("RYZEN")
        && !cpu.contains("THREADRIPPER");
    let chip = compat["motherboard"]["chipset_hint"].as_str().unwrap_or("");
    let radeon = graphics.iter().any(|g| {
        g["status"] == "candidate" && g["id"].as_str().is_some_and(|id| id.starts_with("1002:"))
    });
    let mut acpi = vec![];
    let mut add = |file: &str, enabled: bool, reason: &str| {
        acpi.push(json!({"file":file,"enabled":enabled,"reason":reason}))
    };
    if desktop && (amd || (6..=14).contains(&generation)) {
        add(
            "SSDT-EC-USBX-DESKTOP.aml",
            true,
            "Masaüstü EC ve USB güç özellikleri",
        );
    } else if laptop && (6..=10).contains(&generation) {
        add(
            "SSDT-EC-USBX-LAPTOP.aml",
            true,
            "Dizüstü EC ve USB güç özellikleri",
        );
    }
    if (desktop || laptop) && (4..=10).contains(&generation) {
        add(
            "SSDT-PLUG-DRTNIA.aml",
            true,
            "Intel XCPM işlemci güç yönetimi",
        );
    }
    if desktop && (12..=14).contains(&generation) {
        add(
            ALT,
            false,
            "DSDT içinde işlemci Device nesnelerini ve CP00 çakışmasını kontrol ettikten sonra etkinleştirin.",
        );
    }
    if desktop && matches!(generation, 8 | 9) && matches!(chip, "B360" | "H310" | "H370" | "Z390") {
        add(
            "SSDT-PMC.aml",
            true,
            "Intel 300 serisi NVRAM desteği. LPCB yolunu doğrulayın.",
        );
    }
    if desktop && amd && matches!(chip, "B550" | "A520") {
        add("SSDT-CPUR.aml", true, "B550/A520 işlemci tanımları");
    }
    // Model release floors and last supported major OS releases. No default
    // iMac identity on machines for which no profile has been established.
    let profile = match (chassis, generation) {
        ("desktop", 0 | 11..=14) if (amd || generation >= 11) && radeon => {
            if target.is_some_and(|v| v < Version::parse("10.15").unwrap()) {
                Some(("iMacPro1,1", "10.13.2", 15))
            } else {
                Some(("MacPro7,1", "10.15", 26))
            }
        }
        ("desktop", 6) => Some(("iMac17,1", "10.13", 12)),
        ("desktop", 7) => Some(("iMac18,3", "10.13", 13)),
        ("desktop", 8 | 9) => Some(("iMac19,1", "10.14.4", 15)),
        ("desktop", 10) if cpu.contains("I9-10900K") => Some(("iMac20,2", "10.15.6", 26)),
        ("desktop", 10) => Some(("iMac20,1", "10.15.6", 26)),
        ("laptop", 7) => Some(("MacBookPro14,1", "10.13", 13)),
        ("laptop", 8 | 9)
            if cpu.split_whitespace().any(|word| {
                word.contains('-') && (word.ends_with('H') || word.ends_with("HK"))
            }) =>
        {
            Some(("MacBookPro15,1", "10.13.6", 15))
        }
        ("laptop", 8) => Some(("MacBookPro15,2", "10.13.6", 15)),
        ("laptop", 10) if cpu.contains("G7") || cpu.contains("G4") => {
            Some(("MacBookPro16,2", "10.15.4", 26))
        }
        _ => None,
    };
    let smbios = if let Some((name, min, max)) = profile {
        let floor = Version::parse(min)?;
        let compatible = target.is_none_or(|t| t >= floor && t.major() <= max);
        json!({"model":compatible.then_some(name),"candidate":name,"minimum_macos":min,"maximum_major":max,
        "status":if compatible{"selected"}else{"target_mismatch"}})
    } else {
        json!({"status":"manual","model":null})
    };
    Ok(json!({"chassis":chassis,"acpi":acpi,"smbios":smbios}))
}

fn validate_table(data: &[u8]) -> Result<()> {
    if data.len() < 36
        || &data[..4] != b"SSDT"
        || u32::from_le_bytes(data[4..8].try_into()?) as usize != data.len()
        || data.iter().fold(0u8, |sum, b| sum.wrapping_add(*b)) != 0
    {
        return Err("SSDT başlığı, uzunluğu veya sağlama toplamı hatalı".into());
    }
    Ok(())
}

pub fn stage(
    plan: &Value,
    draft: &Path,
    archive: &[u8],
    fetch: impl Fn(&Value) -> Result<Vec<u8>>,
) -> Result<()> {
    let dir = draft.join("EFI/OC/ACPI");
    fs::create_dir_all(&dir)?;
    let db: Value = serde_json::from_str(include_str!("../acpi.json"))?;
    for row in plan["platform"]["acpi"].as_array().ok_or("ACPI")? {
        let file = row["file"].as_str().ok_or("SSDT")?;
        let bytes = if file == ALT {
            let mut zip = zip::ZipArchive::new(Cursor::new(archive))?;
            let mut bytes = vec![];
            zip.by_name("Docs/AcpiSamples/Binaries/SSDT-PLUG-ALT.aml")?
                .read_to_end(&mut bytes)?;
            bytes
        } else {
            let entry = db.get(file).ok_or("Bilinmeyen SSDT")?;
            fetch(entry)?
        };
        validate_table(&bytes)?;
        std::io::Write::write_all(&mut fs::File::create_new(dir.join(file))?, &bytes)?;
    }
    Ok(())
}

pub fn identity(generic: &mut plist::Dictionary, model: &str, archive: &[u8]) -> Result<()> {
    let (dir, tool) = crate::config::utility(archive, "macserial")?;
    let output = Command::new(tool)
        .current_dir(dir.path())
        .args(["-g", "-m", model, "-n", "1"])
        .output()?;
    if !output.status.success() {
        return Err(format!("macserial başarısız: {model}").into());
    }
    let (serial, mlb) = std::str::from_utf8(&output.stdout)?
        .trim()
        .split_once('|')
        .ok_or("macserial çıktısı geçersiz")?;
    let serial = serial.trim();
    let mlb = mlb.trim();
    if !(11..=12).contains(&serial.len())
        || mlb.len() != 17
        || !serial
            .bytes()
            .chain(mlb.bytes())
            .all(|b| b.is_ascii_alphanumeric())
    {
        return Err("macserial kimlik biçimi geçersiz".into());
    }
    let mut random = [0u8; 22];
    getrandom::fill(&mut random).map_err(|_| "Sistem rastgele sayı kaynağı kullanılamıyor")?;
    random[6] = (random[6] & 0x0f) | 0x40;
    random[8] = (random[8] & 0x3f) | 0x80;
    random[16] = (random[16] & 0xfc) | 2;
    let hex = format!("{:032X}", u128::from_be_bytes(random[..16].try_into()?));
    let uuid = format!(
        "{}-{}-{}-{}-{}",
        &hex[..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..]
    );
    generic.insert("SystemProductName".into(), model.into());
    generic.insert("SystemSerialNumber".into(), serial.into());
    generic.insert("MLB".into(), mlb.into());
    generic.insert("SystemUUID".into(), uuid.into());
    generic.insert("ROM".into(), plist::Value::Data(random[16..].to_vec()));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn profile(cpu: &str, board: &str, chassis: u8, version: &str) -> Value {
        let hw = json!({"chassis_type":chassis,"cpu":cpu,"board":board,"pci":[{"class":"0300","id":"1002:67df"}]});
        crate::evaluate(&hw, Some(Version::parse(version).unwrap())).unwrap()["platform"].clone()
    }
    fn contains(p: &Value, file: &str) -> bool {
        p["acpi"]
            .as_array()
            .unwrap()
            .iter()
            .any(|t| t["file"] == file && t["enabled"] == true)
    }
    #[test]
    fn desktop_and_mobile_are_separate() {
        let p = profile("Intel Core i7-8700", "Z390-A", 3, "13.0");
        assert_eq!(p["smbios"]["model"], "iMac19,1");
        assert!(contains(&p, "SSDT-PMC.aml"));
        assert!(contains(&p, "SSDT-EC-USBX-DESKTOP.aml"));
        assert!(contains(&p, "SSDT-PLUG-DRTNIA.aml"));
        let p = profile("Intel Core i7-8750H", "Z390-A", 10, "13.0");
        assert_eq!(p["smbios"]["model"], "MacBookPro15,1");
        assert!(contains(&p, "SSDT-EC-USBX-LAPTOP.aml"));
        assert!(!contains(&p, "SSDT-PMC.aml"));
        assert!(!contains(&p, "SSDT-EC-USBX-DESKTOP.aml"));
    }
    #[test]
    fn amd_chipset_and_version() {
        for board in ["B550M", "A520", "X570"] {
            let p = profile("AMD Ryzen 5 5600X", board, 3, "13.0");
            assert_eq!(contains(&p, "SSDT-CPUR.aml"), board != "X570");
            assert!(!contains(&p, "SSDT-PLUG-DRTNIA.aml"));
            assert_eq!(p["smbios"]["model"], "MacPro7,1");
        }
        assert_eq!(
            profile("AMD Ryzen 5 5600X", "B550", 3, "10.14")["smbios"]["model"],
            "iMacPro1,1"
        );
    }
    #[test]
    fn avoid_unknown_identity() {
        for (cpu, case) in [
            ("Intel Core i5-10400", 0),
            ("Unknown", 3),
            ("AMD Ryzen 7 6800U", 10),
        ] {
            let p = profile(cpu, "", case, "13.0");
            assert!(p["smbios"]["model"].is_null());
            assert_eq!(p["acpi"], json!([]));
        }
        let p = profile("Intel Core i5-14500", "B760", 3, "14.0");
        assert_eq!(p["acpi"][1]["file"], ALT);
        assert_eq!(p["acpi"][1]["enabled"], false);
    }
    #[test]
    fn version_bounds() {
        for (sku, v, expected) in [
            ("i5-10400", "10.15.5", None),
            ("i5-10400", "10.15.6", Some("iMac20,1")),
            ("i9-10900K", "13.0", Some("iMac20,2")),
            ("i5-8500", "26.0", None),
            ("i7-7700", "14.0", None),
        ] {
            let p = profile(&format!("Intel Core {sku}"), "", 3, v);
            assert_eq!(p["smbios"]["model"].as_str(), expected);
            if expected.is_none() {
                assert_eq!(p["smbios"]["status"], "target_mismatch");
            }
        }
    }
    #[test]
    fn reject_corrupt_aml() {
        let mut data = [0u8; 36];
        data[..4].copy_from_slice(b"SSDT");
        data[4] = 36;
        data[9] = 0u8.wrapping_sub(data.iter().copied().fold(0u8, u8::wrapping_add));
        assert!(validate_table(&data).is_ok());
        assert!(validate_table(&data[..35]).is_err());
        for pos in [0, 4, 9, 35] {
            let mut bad = data;
            bad[pos] ^= 1;
            assert!(validate_table(&bad).is_err());
        }
    }
}
