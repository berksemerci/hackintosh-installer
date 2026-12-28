// SPDX-License-Identifier: GPL-3.0-only
use serde_json::{Value, json};
use std::{error::Error, fs, path::Path};
type Result<T> = std::result::Result<T, Box<dyn Error>>;
mod package;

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
@{cpu=(Get-CimInstance Win32_Processor | Select-Object -First 1).Name; board=(Get-CimInstance Win32_BaseBoard | Select-Object -First 1).Product; pci=$devices} | ConvertTo-Json -Depth 4 -Compress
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
    Ok(json!({"cpu":cpu,"board":board.trim(),"pci":devices}))
}

fn plan(hw: &Value) -> Result<Value> {
    let pci = hw["pci"]
        .as_array()
        .filter(|a| !a.is_empty())
        .ok_or("PCI aygıtı bulunamadı")?;
    let mut names = vec!["OpenCore", "Lilu", "VirtualSMC"];
    let mut notes = vec![
        "Taslak önyüklemeye hazır değildir. CPU, macOS sürümü, ACPI, USB haritası, SMBIOS ve config.plist elle doğrulanmalı.",
    ];
    let cpu = hw["cpu"].as_str().unwrap_or_default();
    if cpu.contains("AMD") {
        notes.push("AMD işlemcilerde çekirdek yamaları ve işlemci ailesi ayrıca incelenmeli.");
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
            ("0200", "10ec:8125") => names.push("LucyRTL8125Ethernet"),
            ("0200", "10ec:8168") => names.push("RealtekRTL8111"),
            ("0200", _) => notes.push("Ethernet denetleyicisi için sürücü elle seçilmeli."),
            ("0280", _) => {
                notes.push("Kablosuz ağ kartı ve macOS sürümü için sürücü desteğini kontrol edin.")
            }
            ("0403", _) => notes.push("AppleALC için ses codec ve layout-id doğrulanmalı."),
            ("0300" | "0302" | "0380", "8086:4680" | "8086:a780" | "8086:4690" | "8086:a782") => {
                notes.push("Bu Intel Xe grafik birimi için macOS hızlandırma desteği yok.")
            }
            ("0300" | "0302" | "0380", gpu) if gpu.starts_with("10de:") => notes.push(
                "NVIDIA modeli kontrol edilmeli. GeForce RTX için macOS hızlandırma desteği yok.",
            ),
            ("0300" | "0302" | "0380", "1002:73ff" | "1002:67df" | "8086:3e92") => {
                names.push("WhateverGreen");
                notes.push("GPU modeli, alt modeli ve hedef macOS sürümünü doğrulayın.");
            }
            _ if class.starts_with("03") => {
                notes.push("GPU uyumluluğu bilinmiyor. Grafik hızlandırmayı kontrol edin.")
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
    Ok(json!({"hardware":hw,"packages":packages,"review":notes,"boot_ready":false}))
}

fn main() -> Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    match args.as_slice() {
        [cmd] if cmd == "scan" => println!("{}", serde_json::to_string_pretty(&plan(&scan()?)?)?),
        [cmd, dir] if cmd == "prepare" => package::prepare(&plan(&scan()?)?, Path::new(dir))?,
        [] => println!("hackintosh-installer scan | prepare <yeni-klasör>"),
        _ => return Err("scan | prepare <yeni-klasör>".into()),
    }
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
        assert_eq!(p["review"].as_array().unwrap().len(), 3);
        assert!(p["packages"]["WhateverGreen"].is_null());
    }
}
