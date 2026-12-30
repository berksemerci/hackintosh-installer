// SPDX-License-Identifier: GPL-3.0-only
#![cfg_attr(
    all(windows, feature = "gui", not(test)),
    windows_subsystem = "windows"
)]
use serde_json::{Value, json};
use std::{error::Error, fs, path::Path};
type Result<T> = std::result::Result<T, Box<dyn Error>>;
mod advisor;
mod bundle;
mod compat;
mod config;
mod efi;
mod graphics;
#[cfg(feature = "gui")]
mod gui;
mod guide;
mod lang;
mod media;
mod package;
mod platform;
#[cfg(feature = "gui")]
mod update;
use graphics::Version;

fn command(exe: impl AsRef<std::ffi::OsStr>) -> std::process::Command {
    let cmd = std::process::Command::new(exe);
    #[cfg(windows)]
    let cmd = {
        use std::os::windows::process::CommandExt;
        let mut cmd = cmd;
        cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW, including during the initial scan
        cmd
    };
    cmd
}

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
$cpu=Get-CimInstance Win32_Processor | Select-Object -First 1
$board=Get-CimInstance Win32_BaseBoard | Select-Object -First 1
$ram=try { (Get-CimInstance Win32_PhysicalMemory | Measure-Object -Property Capacity -Sum).Sum } catch { $null }
$bios=try { (Get-CimInstance Win32_BIOS | Select-Object -First 1).SMBIOSBIOSVersion } catch { $null }
$storage=try { @(Get-CimInstance Win32_DiskDrive | ForEach-Object { @{model=$_.Model;bytes=$_.Size;firmware=$_.FirmwareRevision} }) } catch { $null }
@{cores=$cpu.NumberOfCores;threads=$cpu.NumberOfLogicalProcessors;memory_bytes=$ram;board_vendor=$board.Manufacturer;bios=$bios;disk_details=@($storage);chassis_type=$chassis; disks=if ($null -eq $disks) { $null } else { ,@($disks) }; cpu=$cpu.Name; board=$board.Product; pci=$devices} | ConvertTo-Json -Depth 4 -Compress
"#;
    let out = crate::command("powershell.exe")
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
    use std::path::PathBuf;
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

    let read_text = |p: PathBuf| fs::read_to_string(p).ok().map(|s| s.trim().to_string());
    let vendor = read_text(root.join("sys/class/dmi/id/board_vendor"));
    let bios = read_text(root.join("sys/class/dmi/id/bios_version"));
    let memory = read_text(root.join("proc/meminfo")).and_then(|s| {
        s.lines()
            .find(|l| l.starts_with("MemTotal:"))?
            .split_whitespace()
            .nth(1)?
            .parse::<u64>()
            .ok()?
            .checked_mul(1024)
    });
    let number = |key: &str| {
        cpuinfo
            .lines()
            .filter_map(|l| l.split_once(':'))
            .find(|(k, _)| k.trim() == key)
            .and_then(|(_, v)| v.trim().parse::<u32>().ok())
    };
    let disk_details = fs::read_dir(root.join("sys/block")).ok().map(|entries| {
        entries
            .flatten()
            .filter_map(|entry| {
                let path = entry.path();
                let model = read_text(path.join("device/model")).filter(|m| !m.is_empty())?;
                let size = read_text(path.join("size"))
                    .and_then(|s| s.parse::<u64>().ok()?.checked_mul(512));
                let firmware = read_text(path.join("device/firmware_rev"))
                    .or_else(|| read_text(path.join("device/rev")));
                Some(json!({"model":model,"bytes":size,"firmware":firmware}))
            })
            .collect::<Vec<_>>()
    });
    let disks = disk_details
        .as_ref()
        .map(|a| a.iter().map(|d| &d["model"]).collect::<Vec<_>>());
    let chassis = fs::read_to_string(root.join("sys/class/dmi/id/chassis_type"))
        .ok()
        .and_then(|v| v.trim().parse::<u8>().ok());
    Ok(
        json!({"cores":number("cpu cores"),"threads":number("siblings"),"memory_bytes":memory,"bios":bios,"board_vendor":vendor,"disk_details":disk_details,"chassis_type":chassis,"cpu":cpu,"board":board.trim(),"pci":devices,"disks":disks}),
    )
}

#[cfg(test)]
fn plan(hw: &Value) -> Result<Value> {
    evaluate(hw, None)
}

fn evaluate(hw: &Value, target: Option<Version>) -> Result<Value> {
    let mut plan = analyze_profile(hw, target)?;
    plan["advice"] = advisor::advice(hw, &plan)?;
    Ok(plan)
}

fn analyze_profile(hw: &Value, target: Option<Version>) -> Result<Value> {
    let mut graphics = vec![];
    let pci = hw["pci"]
        .as_array()
        .filter(|a| !a.is_empty())
        .ok_or(crate::lang::pick(
            "PCI aygıtı bulunamadı",
            "No PCI devices found",
        ))?;
    let mut names = vec!["OpenCore", "Lilu", "VirtualSMC"];
    let mut notes = vec![crate::lang::pick(
        "Taslak önyüklemeye hazır değildir. CPU, macOS sürümü, ACPI, USB haritası, SMBIOS ve config.plist elle doğrulanmalı.",
        "The draft is not ready to boot. Verify CPU, macOS version, ACPI, USB mapping, SMBIOS and config.plist manually.",
    )];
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
        notes.push(crate::lang::pick(
            "PCI ekran kartı algılanmadı. Grafik desteği doğrulanamadı.",
            "No PCI GPU detected. Verify graphics support manually.",
        ));
    }
    for dev in pci {
        let id = dev["id"].as_str().ok_or("PCI ID")?;
        let class = dev["class"].as_str().ok_or("PCI class")?;
        match (class, id) {
            ("0403", _) => notes.push(crate::lang::pick(
                "AppleALC için ses codec ve layout-id doğrulanmalı.",
                "Verify the audio codec and layout-id for AppleALC.",
            )),
            _ if class.starts_with("03") => {
                let (mut row, select, mut note) = graphics::assess(id, target);
                row["name"] = dev["name"].clone();
                if id == "10de:2d05"
                    || (id.starts_with("10de:")
                        && dev["name"]
                            .as_str()
                            .is_some_and(|n| n.to_ascii_uppercase().contains("RTX")))
                {
                    note = crate::lang::pick(
                        "GeForce RTX için macOS grafik hızlandırma sürücüsü yok.",
                        "GeForce RTX has no macOS graphics acceleration driver.",
                    );
                    row["status"] = json!("unsupported");
                    row["note"] = json!(note);
                }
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
        Some("manual") => notes.push(crate::lang::pick(
            "SMBIOS profili belirlenemedi. PlatformInfo otomasyonu kapalı.",
            "No SMBIOS profile found. Automatic PlatformInfo generation is disabled.",
        )),
        Some("target_mismatch") => notes.push(crate::lang::pick(
            "SMBIOS adayı hedef macOS sürümünü desteklemiyor. Kimlik üretilmedi.",
            "The proposed SMBIOS does not support the target macOS. No identity was generated.",
        )),
        _ if target.is_none() => notes.push(crate::lang::pick(
            "Hedef sürüm belirtilmedi. SMBIOS sürüm sınırlarını kontrol edin.",
            "No target version selected. Check SMBIOS version limits.",
        )),
        _ => (),
    }
    Ok(
        json!({"platform":platform,"compatibility":compatibility,"hardware":hw,"target_macos":target.map(Version::label),"graphics":graphics,"packages":packages,"review":notes,"boot_ready":false}),
    )
}

fn main() -> Result<()> {
    let mut args: Vec<_> = std::env::args().skip(1).collect();
    let mut english = lang::Preferences::load().english;
    if args.first().is_some_and(|s| s == "--lang") {
        english = match args.get(1).map(String::as_str) {
            Some("en") => true,
            Some("tr") => false,
            _ => return Err("--lang tr|en".into()),
        };
        args.drain(0..2);
    }
    lang::set(english);

    #[cfg(feature = "gui")]
    if args.is_empty() || args == ["gui"] {
        return gui::run();
    }
    #[cfg(all(windows, feature = "gui", not(test)))]
    {
        use windows_sys::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};
        // SAFETY: attach only to the existing parent console; no pointers are passed.
        unsafe {
            AttachConsole(ATTACH_PARENT_PROCESS);
        }
    }
    if let [cmd, root, dest] = args.as_slice()
        && matches!(cmd.as_str(), "image" | "usb")
    {
        media::build(Path::new(root), Path::new(dest), cmd == "usb", |s| {
            println!("{s}")
        })?;
        println!(
            "{}",
            crate::local_format!("Medya doğrulandı.", "Media verified.")
        );
        return Ok(());
    }
    if args.first().is_some_and(|s| s.starts_with("efi-")) {
        let list = efi::volumes()?;
        let find = |s: &String| {
            list.iter()
                .find(|v| v.root == Path::new(s))
                .ok_or(crate::lang::pick(
                    "Bölüm bulunamadı. efi-list ile kontrol edin.",
                    "Partition not found. Check efi-list.",
                ))
        };
        let (src,dst,job)=match args.as_slice(){
            [cmd] if cmd=="efi-list"=>{
                for v in &list{
                    println!("{}",v.label());
                    if v.root.join("EFI/OC").is_dir(){for row in efi::inventory(&v.root)?{println!("  {row}")}}
                }
                return Ok(())
            }
            [cmd,usb,esp,flag] if cmd=="efi-copy" && flag=="--confirm"=>(find(usb)?,find(esp)?,efi::Job::Transfer),
            [cmd,path,mode,flag] if cmd=="efi-update" && flag=="--confirm" && matches!(mode.as_str(),"core"|"kexts"|"all")=>{
                let v=find(path)?;
                (v,v,efi::Job::Update{core:mode!="kexts",kexts:mode!="core"})
            }
            _=>return Err(crate::lang::pick("efi-list | efi-copy <usb> <esp> --confirm | efi-update <kök> <core|kexts|all> --confirm", "efi-list | efi-copy <usb> <esp> --confirm | efi-update <root> <core|kexts|all> --confirm").into())
        };
        println!("{}", efi::apply(src, dst, job, |s| println!("{s}"))?);
        return Ok(());
    }
    if args == ["disks"] {
        println!(
            "{}",
            crate::local_format!(
                "DİKKAT: format-usb seçilen diskin tüm bölümlerini siler.",
                "WARNING: format-usb erases all partitions on the selected drive."
            )
        );
        for disk in media::format::disks()? {
            println!("{}   {}", disk.label(), disk.code());
        }
        return Ok(());
    }
    if let [cmd, root, flag, code] = args.as_slice()
        && cmd == "format-usb"
        && flag == "--erase"
    {
        let list = media::format::disks()?;
        let matches: Vec<_> = list.iter().filter(|d| d.code() == *code).collect();
        let [disk] = matches.as_slice() else {
            return Err(crate::lang::pick(
                "Tek bir USB seçmek için disks çıktısındaki silme kodu gerekli.",
                "Select one USB disk using the erase code shown by disks.",
            )
            .into());
        };
        println!(
            "{}",
            crate::local_format!(
                "TÜM BÖLÜMLER SİLİNECEK: {}",
                "ALL PARTITIONS WILL BE ERASED: {}",
                disk.label()
            )
        );
        media::format::prepare(Path::new(root), disk, code, |s| println!("{s}"))?;
        println!(
            "{}",
            crate::local_format!(
                "USB doğrulandı. Güvenle çıkarıp yeniden takın.",
                "USB verified. Safely eject and reconnect it."
            )
        );
        return Ok(());
    }
    if args == ["drives"] {
        for path in media::drives()? {
            println!("{}", path.display());
        }
        return Ok(());
    }
    let help_text = crate::lang::pick(
        "hackintosh-installer disks | format-usb <draft> --erase <SIL-kodu> (tüm disk silinir)\nhackintosh-installer drives | image <draft> <disk.img> | usb <draft> <USB-kökü>\nhackintosh-installer bundle <folder> [--boot-url <https-url|dhcp> [--net-stack firmware|tls|http|full]] [--macos 15.0]\nhackintosh-installer gui (GUI özelliğiyle)\nhackintosh-installer scan | analyze <report.json> | prepare <yeni-klasör> [--macos 12.1]\nhackintosh-installer validate <config.plist> [OpenCore.zip]",
        "hackintosh-installer disks | format-usb <draft> --erase <SIL-code> (erases entire disk)\nhackintosh-installer drives | image <draft> <disk.img> | usb <draft> <USB-root>\nhackintosh-installer bundle <folder> [--boot-url <https-url|dhcp> [--net-stack firmware|tls|http|full]] [--macos 15.0]\nhackintosh-installer gui (GUI builds)\nhackintosh-installer scan | analyze <report.json> | prepare <new-folder> [--macos 12.1]\nhackintosh-installer validate <config.plist> [OpenCore.zip]",
    );
    let (args, mut target) = match args.as_slice() {
        [rest @ .., flag, v] if flag == "--macos" => (rest, Some(Version::parse(v)?)),
        other => (other, None),
    };
    if let [cmd, folder, options @ ..] = args
        && cmd == "bundle"
    {
        let (options, stack) = match options {
            [flag, _url, option, stack] if flag == "--boot-url" && option == "--net-stack" => {
                (&options[..2], stack.as_str())
            }
            _ => (options, "firmware"),
        };
        let network = match options {
            [] => None,
            [flag, url] if flag == "--boot-url" => Some(url.as_str()),
            _ => return Err(help_text.into()),
        };
        let hw = scan()?;
        if target.is_none() {
            let base = evaluate(&hw, None)?;
            target = base["advice"]["recommended"]
                .as_str()
                .map(Version::parse)
                .transpose()?;
        }
        let mut plan = evaluate(&hw, target)?;
        if network.is_some() {
            plan["network_stack"] = stack.into();
        }
        bundle::create(&plan, Path::new(folder), network, |s| println!("{s}"))?;
        return Ok(());
    }
    if let [cmd, file, rest @ ..] = args
        && cmd == "validate"
        && target.is_none()
    {
        let bytes = match rest {
            [] => package::download(
                &serde_json::from_str::<Value>(include_str!("../catalog.json"))?["OpenCore"],
            )?,
            [zip] => fs::read(zip)?,
            _ => return Err(help_text.into()),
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
            println!("hackintosh-installer --lang tr|en <command>\n{help_text}");
            return Ok(());
        }
        [cmd] if cmd == "--help" => {
            println!("hackintosh-installer --lang tr|en <command>\n{help_text}");
            return Ok(());
        }
        _ => return Err(help_text.into()),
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
