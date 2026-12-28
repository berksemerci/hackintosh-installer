// SPDX-License-Identifier: GPL-3.0-only
use serde_json::{Value, json};
use std::{error::Error, fs, path::Path};
type Result<T> = std::result::Result<T, Box<dyn Error>>;
mod compat;
mod config;
mod graphics;
mod package;
mod platform;
use graphics::Version;

#[cfg(windows)]
fn scan() -> Result<Value> {
    let script = r#"
$ErrorActionPreference='Stop'
[Console]::OutputEncoding=[Text.UTF8Encoding]::new($false)
$devices = @(Get-CimInstance Win32_PnPEntity -Filter "PNPDeviceID LIKE 'PCI%'" | ForEach-Object {
 if ($_.PNPDeviceID -match '^PCI\\VEN_([0-9A-F]{4})&DEV_([0-9A-F]{4})') {
  $id=($Matches[1]+':'+$Matches[2]).ToLowerInvariant()
  $class='unknown'
  if (($_.CompatibleID -join ' ') -match 'CC_([0-9A-F]{4})') {$class=$Matches[1].ToLowerInvariant()}
  @{id=$id;name=$_.Name;class=$class}
 }
})
$disks = try { @(Get-CimInstance Win32_DiskDrive | ForEach-Object { if ($_.Model) { $_.Model.Trim() } }) } catch { $null }
$chassis=try { (Get-CimInstance Win32_SystemEnclosure | Select-Object -First 1).ChassisTypes[0] } catch { $null }
@{chassis_type=$chassis; disks=if ($null -eq $disks) { $null } else { ,@($disks) }; cpu=(Get-CimInstance Win32_Processor | Select-Object -First 1).Name; board=(Get-CimInstance Win32_BaseBoard | Select-Object -First 1).Product; pci=$devices} | ConvertTo-Json -Depth 4 -Compress
"#;
    let out = std::process::Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .output()?;
    if !out.status.success() {
        return Err(format!("CIM: {}", String::from_utf8_lossy(&out.stderr)).into());
    }
    Ok(serde_json::from_slice(&out.stdout)?)
}

#[cfg(target_os = "linux")]
fn scan() -> Result<Value> {
    scan_linux(Path::new("/"))
}
#[cfg(any(test, target_os = "linux"))]
fn scan_linux(root: &Path) -> Result<Value> {
    let cpuinfo = fs::read_to_string(root.join("proc/cpuinfo"))?;
    let cpu = cpuinfo
        .lines()
        .filter_map(|l| l.split_once(':'))
        .find(|(k, _)| k.trim() == "model name")
        .map(|(_, v)| v.trim())
        .unwrap_or("unknown");
    let board = fs::read_to_string(root.join("sys/class/dmi/id/board_name")).unwrap_or_default();
    let mut devices = vec![];
    for entry in fs::read_dir(root.join("sys/bus/pci/devices"))? {
        let path = entry?.path();
        let read = |key: &str| -> Result<String> {
            Ok(fs::read_to_string(path.join(key))?
                .trim()
                .trim_start_matches("0x")
                .to_ascii_lowercase())
        };
        devices.push(json!({"id":format!("{}:{}",read("vendor")?,read("device")?),"class":read("class")?.get(..4).ok_or("PCI class")?}));
    }
    let disks = fs::read_dir(root.join("sys/block")).ok().map(|entries| {
        entries
            .flatten()
            .filter_map(|entry| fs::read_to_string(entry.path().join("device/model")).ok())
            .map(|m| m.trim().to_owned())
            .filter(|m| !m.is_empty())
            .collect::<Vec<_>>()
    });
    let chassis = fs::read_to_string(root.join("sys/class/dmi/id/chassis_type"))
        .ok()
        .and_then(|v| v.trim().parse::<u8>().ok());
    Ok(json!({"chassis_type":chassis,"cpu":cpu,"board":board.trim(),"pci":devices,"disks":disks}))
}

#[cfg(test)]
fn plan(hw: &Value) -> Result<Value> {
    evaluate(hw, None)
}

fn evaluate(hw: &Value, target: Option<Version>) -> Result<Value> {
    let mut graphics = vec![];
    let pci = hw["pci"]
        .as_array()
        .filter(|a| !a.is_empty())
        .ok_or("PCI aygıtı bulunamadı")?;
    let mut names = vec!["OpenCore", "Lilu", "VirtualSMC"];
    let mut notes = vec![
        "Taslak önyüklemeye hazır değildir. CPU, macOS sürümü, ACPI, USB haritası, SMBIOS ve config.plist elle doğrulanmalı.",
    ];
    let compatibility = compat::assess(hw, target)?;
    for key in ["ethernet", "wifi"] {
        for row in compatibility[key].as_array().unwrap() {
            if let Some(kext) = row["kext"].as_str() {
                names.push(kext);
            }
            notes.push(row["note"].as_str().unwrap());
        }
    }
    for key in ["cpu", "motherboard"] {
        let row = &compatibility[key];
        if row["model"].as_str().is_some_and(|s| !s.is_empty()) {
            notes.push(row["note"].as_str().unwrap());
        }
    }
    for key in ["controllers", "disks"] {
        if let Some(rows) = compatibility["storage"][key].as_array() {
            for row in rows {
                notes.push(row["note"].as_str().unwrap());
            }
        }
    }
    if !pci
        .iter()
        .any(|d| d["class"].as_str().is_some_and(|c| c.starts_with("03")))
    {
        notes.push("PCI ekran kartı algılanmadı. Grafik desteği doğrulanamadı.");
    }
    for dev in pci {
        let id = dev["id"].as_str().ok_or("PCI ID")?;
        let class = dev["class"].as_str().ok_or("PCI class")?;
        match (class, id) {
            ("0403", _) => notes.push("AppleALC için ses codec ve layout-id doğrulanmalı."),
            _ if class.starts_with("03") => {
                let (row, select, note) = graphics::assess(id, target);
                if select {
                    names.push("WhateverGreen");
                }
                graphics.push(row);
                notes.push(note);
            }
            _ => (),
        }
    }
    notes.sort();
    notes.dedup();
    let catalog: Value = serde_json::from_str(include_str!("../catalog.json"))?;
    let mut packages = json!({});
    for name in names {
        packages[name] = catalog[name].clone();
    }
    let platform = platform::plan(hw, &compatibility, &graphics, target)?;
    match platform["smbios"]["status"].as_str() {
        Some("manual") => {
            notes.push("SMBIOS profili belirlenemedi. PlatformInfo otomasyonu kapalı.")
        }
        Some("target_mismatch") => {
            notes.push("SMBIOS adayı hedef macOS sürümünü desteklemiyor. Kimlik üretilmedi.")
        }
        _ if target.is_none() => {
            notes.push("Hedef sürüm belirtilmedi. SMBIOS sürüm sınırlarını kontrol edin.")
        }
        _ => (),
    }
    Ok(
        json!({"platform":platform,"compatibility":compatibility,"hardware":hw,"target_macos":target.map(Version::label),"graphics":graphics,"packages":packages,"review":notes,"boot_ready":false}),
    )
}

fn main() -> Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();

    const HELP: &str = "hackintosh-installer scan | analyze <report.json> | prepare <yeni-klasör> [--macos 12.1]\nhackintosh-installer validate <config.plist> [OpenCore.zip]";
    let (args, mut target) = match args.as_slice() {
        [rest @ .., flag, v] if flag == "--macos" => (rest, Some(Version::parse(v)?)),
        other => (other, None),
    };
    if let [cmd, file, rest @ ..] = args
        && cmd == "validate"
        && target.is_none()
    {
        let bytes = match rest {
            [] => package::download(
                &serde_json::from_str::<Value>(include_str!("../catalog.json"))?["OpenCore"],
            )?,
            [zip] => fs::read(zip)?,
            _ => return Err(HELP.into()),
        };
        print!("{}", config::validate(&bytes, Path::new(file), None)?);
        return Ok(());
    }
    let hw = match args {
        [cmd] if cmd == "scan" => scan()?,
        [cmd, dir] if cmd == "prepare" => {
            return package::prepare(&evaluate(&scan()?, target)?, Path::new(dir));
        }
        [cmd, file] if cmd == "analyze" => {
            let report: Value = serde_json::from_slice(&fs::read(file)?)?;
            if target.is_none() {
                target = report["target_macos"]
                    .as_str()
                    .map(Version::parse)
                    .transpose()?;
            }
            report["hardware"].clone()
        }
        [] => {
            println!("{HELP}");
            return Ok(());
        }
        [cmd] if cmd == "--help" => {
            println!("{HELP}");
            return Ok(());
        }
        _ => return Err(HELP.into()),
    };
    println!("{}", serde_json::to_string_pretty(&evaluate(&hw, target)?)?);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn linux_inventory() {
        let hw = scan_linux(Path::new("tests/linux")).unwrap();
        assert_eq!(hw["cpu"], "AMD Ryzen");
        assert_eq!(hw["pci"][0]["id"], "10ec:8125");
        assert!(plan(&hw).unwrap()["packages"]["LucyRTL8125Ethernet"].is_object());
    }
    #[test]
    fn multi_gpu() {
        let mut hw = json!({"pci":[{"id":"1002:73ff","class":"0300"}]});
        let t = Some(Version::parse("11.4").unwrap());
        assert!(evaluate(&hw, t).unwrap()["packages"]["WhateverGreen"].is_null());
        hw["pci"]
            .as_array_mut()
            .unwrap()
            .push(json!({"id":"1002:73bf","class":"0302"}));
        let p = evaluate(&hw, t).unwrap();
        assert!(p["packages"]["WhateverGreen"].is_object());
        assert_eq!(p["graphics"][0]["status"], "below_minimum");
        assert_eq!(p["graphics"][1]["status"], "candidate");
    }
    #[test]
    fn different_profiles() {
        for (id, package) in [
            ("10ec:8168", "RealtekRTL8111"),
            ("10ec:8125", "LucyRTL8125Ethernet"),
            ("8086:0000", ""),
        ] {
            let p =
                plan(&json!({"pci":[{"class":"0200","id":id},{"class":"0300","id":"1002:73ff"}]}))
                    .unwrap();
            assert_eq!(
                p["packages"].as_object().unwrap().len(),
                if package.is_empty() { 4 } else { 5 }
            );
            if !package.is_empty() {
                assert!(p["packages"][package].is_object());
            }
            assert!(p["packages"]["WhateverGreen"].is_object());
        }
    }
    #[test]
    fn no_false_positive() {
        assert!(plan(&json!({"pci":[]})).is_err());
        let p = plan(
            &json!({"pci":[{"class":"0300","id":"8086:a780"},{"class":"0302","id":"10de:1234"}]}),
        )
        .unwrap();
        assert_eq!(p["boot_ready"], false);
        assert_eq!(p["platform"]["smbios"]["status"], "manual");
        assert!(p["packages"]["WhateverGreen"].is_null());
    }
}
