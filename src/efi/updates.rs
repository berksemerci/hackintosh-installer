// SPDX-License-Identifier: GPL-3.0-only
use super::*;

fn version(s: &str) -> Option<[u32; 3]> {
    let s = s.trim_start_matches('v').trim_start_matches('.');
    let mut parts = s.split('.');
    let mut out = [0; 3];
    for n in &mut out {
        *n = parts.next()?.parse().ok()?
    }
    parts.next().is_none().then_some(out)
}
fn installed(dir: &Path) -> Option<String> {
    let info = plist::Value::from_file(dir.join("Contents/Info.plist")).ok()?;
    let dict = info.as_dictionary()?;
    dict.get("CFBundleShortVersionString")
        .or_else(|| dict.get("CFBundleVersion"))?
        .as_string()
        .map(str::to_owned)
}
fn older(dir: &Path, target: &str) -> bool {
    matches!((installed(dir).as_deref().and_then(version),version(target)),(Some(a),Some(b)) if a<b)
}

pub fn inventory(root: &Path) -> Result<Vec<String>> {
    let catalog: Value = serde_json::from_str(include_str!("../../catalog.json"))?;
    let mut rows = vec![crate::local_format!(
        "OpenCore • katalog {}",
        "OpenCore • catalog {}",
        catalog["OpenCore"]["version"].as_str().unwrap_or_default()
    )];
    let kexts = root.join("EFI/OC/Kexts");
    if kexts.is_dir() {
        for e in fs::read_dir(kexts)? {
            let path = e?.path();
            if path.extension().is_none_or(|x| x != "kext") {
                continue;
            }
            let name = path
                .file_stem()
                .and_then(|s| s.to_str())
                .ok_or(crate::lang::pick("Kext adı", "Kext name"))?;
            let current = installed(&path).unwrap_or_else(|| "?".into());
            let status = match catalog[name]["version"].as_str() {
                Some(v) if older(&path, v) => format!("→ {v}"),
                Some(v) => {
                    crate::local_format!("• korunacak (katalog {v})", "• keep (catalog {v})")
                }
                None => crate::lang::pick("• katalog dışı, korunacak", "• keep (outside catalog)")
                    .into(),
            };
            rows.push(format!("{name} {current}  {status}"));
        }
    }
    Ok(rows)
}

pub(super) fn refresh(
    efi: &Path,
    catalog: &Value,
    archive: &[u8],
    core: bool,
    kexts: bool,
    fetch: impl Fn(&Value) -> Result<Vec<u8>>,
    progress: impl Fn(&str),
) -> Result<Vec<String>> {
    if efi.join("OC/vault.plist").exists() || efi.join("OC/vault.sig").exists() {
        return Err(crate::lang::pick(
            "Vault korumalı EFI otomatik güncellenemez.",
            "Cannot automatically update a Vault-protected EFI.",
        )
        .into());
    }
    let mut changed = vec![];
    if core {
        let mut zip = zip::ZipArchive::new(std::io::Cursor::new(archive))?;
        let mut paths = vec![
            BOOT.to_owned(),
            "OC/OpenCore.efi".to_owned(),
            "OC/Drivers/OpenRuntime.efi".to_owned(),
        ];
        for folder in ["OC/Drivers", "OC/Tools"] {
            if efi.join(folder).is_dir() {
                for e in fs::read_dir(efi.join(folder))? {
                    let name = e?.file_name().to_string_lossy().into_owned();
                    let rel = format!("{folder}/{name}");
                    if name.ends_with(".efi")
                        && !paths.contains(&rel)
                        && zip.file_names().any(|s| s == format!("X64/EFI/{rel}"))
                    {
                        paths.push(rel)
                    }
                }
            }
        }
        let mut updated = false;
        for path in paths {
            let mut data = vec![];
            zip.by_name(&format!("X64/EFI/{path}"))?
                .read_to_end(&mut data)?;
            let dest = efi.join(path);
            if fs::read(&dest).ok().as_deref() != Some(&data) {
                fs::write(dest, data)?;
                updated = true;
            }
        }
        if updated {
            changed.push(format!(
                "OpenCore {}",
                catalog["OpenCore"]["version"].as_str().unwrap_or_default()
            ))
        }
    }
    if kexts {
        for (name, entry) in catalog
            .as_object()
            .ok_or(crate::lang::pick("Katalog", "Catalog"))?
        {
            if name == "OpenCore" {
                continue;
            }
            let rel = format!("OC/Kexts/{name}.kext");
            let dir = efi.join(&rel);
            let target = entry["version"]
                .as_str()
                .ok_or(crate::lang::pick("Katalog sürümü", "Catalog version"))?;
            if !dir.is_dir() || !older(&dir, target) {
                continue;
            }
            progress(&crate::local_format!(
                "{name} {target} indiriliyor…",
                "Downloading {name} {target}…"
            ));
            let bytes = fetch(entry)?;
            package::verify(&bytes, entry["sha256"].as_str().ok_or("Kext SHA-256")?)?;
            let temp = tempfile::tempdir_in(
                efi.parent()
                    .ok_or(crate::lang::pick("Çalışma dizini", "Working directory"))?,
            )?;
            package::extract(name, &bytes, temp.path())?;
            let new = temp.path().join("EFI").join(rel);
            if installed(&new).as_deref().and_then(version) != version(target) {
                return Err(crate::local_format!(
                    "{name} paket sürümü eşleşmedi",
                    "{name} package version mismatch"
                )
                .into());
            }
            // Only the disposable staging copy is replaced here.
            fs::rename(&dir, temp.path().join("old"))?;
            fs::rename(new, dir)?;
            changed.push(format!("{name} {target}"));
        }
    }
    Ok(changed)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn numeric_versions() {
        assert!(version("v.3.0.2") > version("2.10.0"));
        assert!(version("1.10.1") > version("v1.9.9"));
        assert_eq!(version("1.3.4-beta"), None)
    }
}
