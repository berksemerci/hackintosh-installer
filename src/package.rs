// SPDX-License-Identifier: GPL-3.0-only
use super::{Path, Result, Value, fs};
use sha2::{Digest, Sha256};
use std::{
    io::{self, Cursor},
    process::Command,
};

fn verify(bytes: &[u8], expected: &str) -> Result<()> {
    let actual = Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>();
    if actual != expected {
        return Err("SHA-256 uyuşmuyor".into());
    }
    Ok(())
}

fn extract(name: &str, bytes: &[u8], root: &Path) -> Result<()> {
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
                return Err("Geçersiz arşiv yolu".into());
            }
            format!("EFI/OC/Kexts/{marker}{tail}")
        };
        let output = root.join(&dest);
        fs::create_dir_all(output.parent().unwrap())?;
        io::copy(&mut file, &mut fs::File::create_new(output)?)?;
        written.push(dest);
    }
    if name == "OpenCore" {
        if written.len() != 5 {
            return Err("Eksik OpenCore arşivi".into());
        }
    } else {
        for tail in ["Info.plist".to_owned(), format!("MacOS/{name}")] {
            if !written.contains(&format!("EFI/OC/Kexts/{marker}Contents/{tail}")) {
                return Err(format!("Eksik kext: {name}").into());
            }
        }
    }
    Ok(())
}

pub fn prepare(plan: &Value, root: &Path) -> Result<()> {
    if std::env::consts::ARCH != "x86_64" {
        return Err("Yalnız x86_64 destekleniyor".into());
    }
    fs::create_dir(root)?;
    let draft = root.join("incomplete");
    fs::create_dir(&draft)?;
    fs::write(draft.join("report.json"), serde_json::to_vec_pretty(plan)?)?;
    for (name, entry) in plan["packages"].as_object().ok_or("Katalog")? {
        let url = entry["url"].as_str().ok_or("URL")?;
        eprintln!("{name} {}", entry["version"]);
        let curl = if cfg!(windows) { "curl.exe" } else { "curl" };
        let output = Command::new(curl)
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
        extract(name, &output.stdout, &draft)?;
    }
    fs::create_dir_all(draft.join("EFI/OC/ACPI"))?;
    fs::rename(draft, root.join("draft"))?;
    println!("Taslak hazır. Önyükleme için uygun değil. draft/report.json dosyasını inceleyin.");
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
}
