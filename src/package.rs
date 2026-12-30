// SPDX-License-Identifier: GPL-3.0-only
use super::{Path, Result, Value, fs};
use sha2::{Digest, Sha256};
use std::io::{self, Cursor};

pub(crate) fn digest(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>()
}
pub(crate) fn verify(bytes: &[u8], expected: &str) -> Result<()> {
    if digest(bytes) != expected {
        return Err(crate::lang::pick("SHA-256 uyuşmuyor", "SHA-256 mismatch").into());
    }
    Ok(())
}

pub(crate) fn extract(name: &str, bytes: &[u8], root: &Path) -> Result<()> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes))?;
    let mut written = vec![];
    let marker = format!("{name}.kext/");
    for i in 0..zip.len() {
        let mut file = zip.by_index(i)?;
        let path = file.name();
        if file.is_dir() || path.starts_with("__MACOSX/") {
            continue;
        }
        let dest = if name == "OpenCore" {
            match path {
                "Docs/Sample.plist" => "Sample.plist".to_owned(),
                "X64/EFI/BOOT/BOOTx64.efi"
                | "X64/EFI/OC/OpenCore.efi"
                | "X64/EFI/OC/Drivers/OpenRuntime.efi"
                | "X64/EFI/OC/Drivers/OpenNetworkBoot.efi"
                | "X64/EFI/OC/Drivers/OpenHfsPlus.efi" => path[4..].to_owned(),
                _ => continue,
            }
        } else {
            let Some((prefix, tail)) = path.split_once(&marker) else {
                continue;
            };
            if !(prefix.is_empty() || prefix == "Kexts/" || prefix.ends_with("/Release/")) {
                continue;
            }
            if !tail.starts_with("Contents/")
                || tail.contains(['\\', ':'])
                || tail.split('/').any(|s| matches!(s, "." | ".." | ""))
            {
                return Err(
                    crate::lang::pick("Geçersiz arşiv yolu", "Invalid archive path").into(),
                );
            }
            format!("EFI/OC/Kexts/{marker}{tail}")
        };
        let output = root.join(&dest);
        fs::create_dir_all(output.parent().unwrap())?;
        io::copy(&mut file, &mut fs::File::create_new(output)?)?;
        written.push(dest);
    }
    if name == "OpenCore" {
        if written.len() != 6 {
            return Err(
                crate::lang::pick("Eksik OpenCore arşivi", "Incomplete OpenCore archive").into(),
            );
        }
    } else {
        for tail in ["Info.plist".to_owned(), format!("MacOS/{name}")] {
            if !written.contains(&format!("EFI/OC/Kexts/{marker}Contents/{tail}")) {
                return Err(
                    crate::local_format!("Eksik kext: {name}", "Missing kext: {name}").into(),
                );
            }
        }
    }
    Ok(())
}

pub fn archive(root: &Path) -> Result<Vec<u8>> {
    let catalog: Value = serde_json::from_str(include_str!("../catalog.json"))?;
    let oc = &catalog["OpenCore"];
    let path = root.join("OpenCore.zip");
    let bytes = if path.exists() {
        fs::read(path)?
    } else {
        download(oc)?
    };
    verify(&bytes, oc["sha256"].as_str().ok_or("OpenCore SHA-256")?)?;
    Ok(bytes)
}

pub fn prepare(plan: &Value, root: &Path) -> Result<()> {
    prepare_with(plan, root, |_| {})
}

pub fn prepare_with(plan: &Value, root: &Path, progress: impl Fn(&str)) -> Result<()> {
    if std::env::consts::ARCH != "x86_64" {
        return Err(
            crate::lang::pick("Yalnız x86_64 destekleniyor", "Only x86_64 is supported").into(),
        );
    }
    fs::create_dir(root)?;
    let draft = root.join("incomplete");
    fs::create_dir(&draft)?;
    fs::write(draft.join("report.json"), serde_json::to_vec_pretty(plan)?)?;
    let mut archive = None;
    for (name, entry) in plan["packages"]
        .as_object()
        .ok_or(crate::lang::pick("Katalog", "Catalog"))?
    {
        progress(&crate::local_format!(
            "{name} indiriliyor ve doğrulanıyor…",
            "Downloading and verifying {name}…"
        ));
        eprintln!("{name} {}", entry["version"]);
        let bytes = download(entry)?;
        extract(name, &bytes, &draft)?;
        if name == "OpenCore" {
            fs::write(draft.join("OpenCore.zip"), &bytes)?;
            archive = Some(bytes);
        }
    }
    progress(crate::lang::pick(
        "ACPI, SMBIOS ve config.plist hazırlanıyor…",
        "Preparing ACPI, SMBIOS and config.plist…",
    ));
    finish(
        plan,
        root,
        &draft,
        archive.as_deref().ok_or("OpenCore")?,
        download,
    )
}

pub fn download(entry: &Value) -> Result<Vec<u8>> {
    let url = entry["url"].as_str().ok_or("URL")?;

    // Only pinned catalog assets may cross this download boundary. Never fetch a boot URI.
    let mut known = false;
    for data in [
        include_str!("../catalog.json"),
        include_str!("../acpi.json"),
    ] {
        let catalog: Value = serde_json::from_str(data)?;
        known |= catalog
            .as_object()
            .ok_or("catalog")?
            .values()
            .any(|v| v["url"] == url && v["sha256"] == entry["sha256"]);
    }
    if !known || !(url.ends_with(".zip") || url.ends_with(".aml")) {
        return Err(crate::lang::pick("Katalog dışı kaynak", "Source outside catalog").into());
    }
    let curl = if cfg!(windows) { "curl.exe" } else { "curl" };
    let output = crate::command(curl)
        .args([
            "-q",
            "-fsSL",
            "--proto",
            "=https",
            "--proto-redir",
            "=https",
            "--max-time",
            "180",
            "--retry",
            "2",
            url,
        ])
        .output()?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).into_owned().into());
    }
    verify(&output.stdout, entry["sha256"].as_str().ok_or("SHA-256")?)?;
    Ok(output.stdout)
}

fn finish(
    plan: &Value,
    root: &Path,
    draft: &Path,
    archive: &[u8],
    fetch: impl Fn(&Value) -> Result<Vec<u8>>,
) -> Result<()> {
    crate::platform::stage(plan, draft, archive, fetch)?;
    crate::config::generate(plan, draft, archive)?;
    let result = crate::config::validate(
        archive,
        &draft.join("EFI/OC/config.plist"),
        Some(&draft.join("ocvalidate.log")),
    );
    let mut report = plan.clone();
    report["validation"] = serde_json::json!({"tool":"ocvalidate","version":plan["packages"]["OpenCore"]["version"],"passed":result.is_ok(),"log":draft.join("ocvalidate.log").is_file().then_some("ocvalidate.log")});
    fs::write(
        draft.join("report.json"),
        serde_json::to_vec_pretty(&report)?,
    )?;
    println!("{}", result?);
    fs::write(
        draft.join(crate::lang::pick(
            "Kurulum-Rehberi.txt",
            "Installation-Guide.txt",
        )),
        crate::guide::document(plan, &[false; 7]),
    )?;

    fs::rename(draft, root.join("draft"))?;
    println!(
        "{}",
        crate::local_format!(
            "Taslak hazır. Önyükleme için uygun değil. draft/report.json dosyasını inceleyin.",
            "Draft created. Review draft/report.json before attempting to boot."
        )
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn digest_check() {
        assert!(
            verify(
                b"abc",
                "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
            )
            .is_ok()
        );
        assert!(
            verify(
                b"abcd",
                "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
            )
            .is_err()
        );
    }
    #[test]
    #[ignore = "Requires local GitHub archives"]
    fn archives() -> Result<()> {
        let c: Value = serde_json::from_str(include_str!("../catalog.json"))?;
        let dir = std::path::PathBuf::from(format!("target/test-{}", std::process::id()));
        fs::create_dir(&dir)?;
        for (name, v) in c.as_object().unwrap() {
            let data = fs::read(format!("target/{name}.zip"))?;
            verify(&data, v["sha256"].as_str().unwrap())?;
            extract(name, &data, &dir)?;
        }
        Ok(())
    }

    #[test]
    #[ignore = "Requires pinned release archives in target"]
    fn real_configs() -> Result<()> {
        use serde_json::json;
        let oc = fs::read("target/OpenCore.zip")?;
        for (cpu, gpu, network, amd, chassis, board, expected) in [
            (
                "Intel Core i7-8750H",
                "8086:3e92",
                "8086:153a",
                false,
                10,
                "Notebook",
                Some("MacBookPro15,1"),
            ),
            (
                "Intel Core i7-9700K",
                "1002:67df",
                "8086:153a",
                false,
                3,
                "Z390",
                Some("iMac19,1"),
            ),
            (
                "AMD Ryzen 7 5800X",
                "1002:73ff",
                "8086:153a",
                true,
                3,
                "B550M PRO",
                Some("MacPro7,1"),
            ),
            (
                "Intel(R) Core(TM) i5-10400",
                "8086:3e92",
                "10ec:8168",
                false,
                3,
                "Z490",
                Some("iMac20,1"),
            ),
            (
                "Intel(R) Core(TM) i5-14500",
                "10de:2d05",
                "10ec:8125",
                false,
                3,
                "B760",
                None,
            ),
        ] {
            let tmp = tempfile::tempdir()?;
            let root = tmp.path();
            let stage = root.join("incomplete");
            fs::create_dir(&stage)?;
            let hw = json!({"chassis_type":chassis,"board":board,"cpu":cpu,"pci":[{"class":"0300","id":gpu},{"class":"0200","id":network},{"class":"0280","id":"8086:2725"}]});
            let mut plan = crate::evaluate(&hw, Some(crate::graphics::Version::parse("13.0")?))?;
            let network = board == "Z390";
            if network {
                crate::bundle::check(&plan)?;
                plan["network_boot"] = "https://boot.example.org/BaseSystem.dmg".into();
                plan["network_stack"] = "full".into();
                fs::write(stage.join("OpenCore.zip"), &oc)?;
            }
            for (name, v) in plan["packages"].as_object().unwrap() {
                let data = fs::read(format!("target/{name}.zip"))?;
                verify(&data, v["sha256"].as_str().unwrap())?;
                extract(name, &data, &stage)?;
            }
            finish(&plan, root, &stage, &oc, |entry| {
                let file = entry["url"].as_str().unwrap().rsplit('/').next().unwrap();
                let data = fs::read(format!("target/{file}"))?;
                verify(&data, entry["sha256"].as_str().unwrap())?;
                Ok(data)
            })?;
            let draft = root.join("draft");
            crate::efi::validate(&draft.join("EFI"), &oc)?;
            if network {
                let img = draft.join("OpenCore.img");
                crate::media::build(&draft, &img, false, |_| {})?;
                assert!(img.metadata()?.len() >= 128 * 1024 * 1024);
            }
            let path = draft.join("EFI/OC/config.plist");
            let report: Value = serde_json::from_slice(&fs::read(draft.join("report.json"))?)?;
            assert_eq!(report["validation"]["passed"], true);
            assert_eq!(report["boot_ready"], false);
            assert!(draft.join("ocvalidate.log").is_file());
            let mut config = plist::Value::from_file(&path)?;
            let top = config.as_dictionary_mut().unwrap();
            assert!(!top.keys().any(|k| k.starts_with("#")));
            let quirks = top["Booter"].as_dictionary().unwrap()["Quirks"]
                .as_dictionary()
                .unwrap();
            assert_eq!(
                quirks["SetupVirtualMap"].as_boolean(),
                Some(board != "Z490")
            );
            assert_eq!(
                quirks["ProtectUefiServices"].as_boolean(),
                Some(matches!(board, "Z390" | "Z490"))
            );
            let kernel = top["Kernel"].as_dictionary().unwrap();
            assert_eq!(
                kernel["Emulate"].as_dictionary().unwrap()["DummyPowerManagement"].as_boolean(),
                Some(amd)
            );
            assert_eq!(
                kernel["Add"].as_array().unwrap().len(),
                plan["packages"].as_object().unwrap().len() - 1
            );
            let drivers = top["UEFI"].as_dictionary().unwrap()["Drivers"]
                .as_array()
                .unwrap();
            assert_eq!(
                drivers.len(),
                if network {
                    3 + crate::bundle::stack(&plan)?.len()
                } else {
                    2
                }
            );
            if network {
                let driver = drivers.last().unwrap().as_dictionary().unwrap();
                assert_eq!(driver["Path"].as_string(), Some("OpenNetworkBoot.efi"));
                assert_eq!(
                    driver["Arguments"].as_string(),
                    Some("https uri=https://boot.example.org/BaseSystem.dmg")
                );
            }
            let misc = top["Misc"].as_dictionary().unwrap();
            let security = misc["Security"].as_dictionary().unwrap();
            assert_eq!(
                security["ScanPolicy"].as_unsigned_integer().unwrap() & 0x00200600,
                0x00200600
            );
            assert_eq!(security["DmgLoading"].as_string(), Some("Signed"));
            assert_eq!(
                misc["Boot"].as_dictionary().unwrap()["HideAuxiliary"].as_boolean(),
                Some(false)
            );
            let acpi = top["ACPI"].as_dictionary().unwrap()["Add"]
                .as_array()
                .unwrap();
            assert_eq!(acpi.len(), if board == "Z390" { 3 } else { 2 });
            assert_eq!(plan["platform"]["smbios"]["model"].as_str(), expected);
            for row in acpi {
                let item = row.as_dictionary().unwrap();
                let file = item["Path"].as_string().unwrap();
                assert!(draft.join("EFI/OC/ACPI").join(file).is_file());
                assert_eq!(
                    item["Enabled"].as_boolean(),
                    Some(file != "SSDT-PLUG-ALT.aml")
                );
            }
            let platform = top["PlatformInfo"].as_dictionary().unwrap();
            let generic = platform["Generic"].as_dictionary().unwrap();
            if let Some(model) = plan["platform"]["smbios"]["model"].as_str() {
                assert_eq!(generic["SystemProductName"].as_string(), Some(model));
                let serial = generic["SystemSerialNumber"].as_string().unwrap();
                assert!(serial.len() >= 11 && !report.to_string().contains(serial));
                assert_eq!(generic["MLB"].as_string().unwrap().len(), 17);
                assert_eq!(generic["SystemUUID"].as_string().unwrap().len(), 36);
                assert_eq!(generic["ROM"].as_data().unwrap()[0] & 3, 2);
            } else {
                assert_eq!(platform["Automatic"].as_boolean(), Some(false));
                assert_eq!(generic["SystemProductName"].as_string(), Some(""));
            }
            top.remove("Kernel");
            let bad = root.join("invalid.plist");
            config.to_file_xml(&bad)?;
            let err = crate::config::validate(&oc, &bad, None).unwrap_err();
            assert!(err.to_string().contains("ocvalidate"), "{err}");
        }
        Ok(())
    }
}
