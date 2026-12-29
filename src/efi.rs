// SPDX-License-Identifier: GPL-3.0-only
use crate::{Result, Value, fs, package};
use std::{
    io::Read,
    path::{Path, PathBuf},
};
mod volumes;
pub use volumes::{Volume, volumes};
mod updates;
pub use updates::inventory;

const BOOT: &str = "BOOT/BOOTx64.efi";
const CONFIG: &str = "OC/config.plist";

fn relative(root: &Path, name: &str) -> Result<PathBuf> {
    let mut path = root.to_owned();
    for part in name.split(['\\', '/']) {
        if matches!(part, "" | "." | "..") || part.contains(':') {
            return Err("Geçersiz EFI yolu".into());
        }
        path.push(part)
    }
    Ok(path)
}

fn plain(path: &Path) -> Result<fs::Metadata> {
    let meta = fs::symlink_metadata(path)?;
    if meta.is_symlink() || (!meta.is_dir() && !meta.is_file()) {
        return Err(format!("Bağlantı veya özel dosya kabul edilmez: {}", path.display()).into());
    }
    Ok(meta)
}

fn copy_tree(src: &Path, dst: &Path) -> Result<()> {
    if plain(src)?.is_dir() {
        fs::create_dir_all(dst)?;
        for e in fs::read_dir(src)? {
            let e = e?;
            copy_tree(&e.path(), &dst.join(e.file_name()))?;
        }
    } else {
        fs::create_dir_all(dst.parent().ok_or("Hedef klasör")?)?;
        let mut f = fs::File::create_new(dst)?;
        std::io::copy(&mut fs::File::open(src)?, &mut f)?;
        f.sync_all()?;
        crate::media::verify(src, fs::File::open(dst)?)?;
    }
    Ok(())
}

fn stage(src: &Path, dst: &Path) -> Result<()> {
    for dir in ["", "OC", "BOOT"] {
        if !plain(&src.join(dir))?.is_dir() {
            return Err("Geçersiz EFI dizini".into());
        }
    }
    for name in ["OC", BOOT] {
        copy_tree(&src.join(name), &dst.join(name))?
    }
    Ok(())
}

pub(crate) fn validate(efi: &Path, archive: &[u8]) -> Result<()> {
    for file in [BOOT, "OC/OpenCore.efi", "OC/Drivers/OpenRuntime.efi"] {
        let mut sig = [0; 2];
        fs::File::open(efi.join(file))?.read_exact(&mut sig)?;
        if &sig != b"MZ" {
            return Err(format!("Geçersiz EFI dosyası: {file}").into());
        }
    }
    let config = efi.join(CONFIG);
    crate::config::validate(archive, &config, None)?;
    let plist = plist::Value::from_file(config)?;
    for (section, key, folder, field) in [
        ("ACPI", "Add", "ACPI", "Path"),
        ("UEFI", "Drivers", "Drivers", "Path"),
        ("Kernel", "Add", "Kexts", "BundlePath"),
        ("Misc", "Tools", "Tools", "Path"),
    ] {
        let entries = plist
            .as_dictionary()
            .and_then(|d| d.get(section))
            .and_then(|v| v.as_dictionary())
            .and_then(|d| d.get(key))
            .and_then(|v| v.as_array())
            .ok_or("Eksik config.plist bölümü")?;
        for entry in entries {
            let row = entry.as_dictionary().ok_or("Geçersiz config girdisi")?;
            if !row
                .get("Enabled")
                .and_then(|x| x.as_boolean())
                .unwrap_or(false)
            {
                continue;
            }
            let name = row
                .get(field)
                .and_then(|x| x.as_string())
                .ok_or("Eksik EFI yolu")?;
            let path = relative(&efi.join("OC").join(folder), name)?;
            if section == "Kernel" {
                for key in ["PlistPath", "ExecutablePath"] {
                    let sub = row
                        .get(key)
                        .and_then(|v| v.as_string())
                        .ok_or("Kext yolu yok")?;
                    if key == "ExecutablePath" && sub.is_empty() {
                        continue;
                    }
                    if !relative(&path, sub)?.is_file() {
                        return Err(format!("Kext bileşeni eksik: {name}/{sub}").into());
                    }
                }
            } else if !path.is_file() {
                return Err(format!("Etkin dosya eksik: {folder}/{name}").into());
            }
        }
    }
    Ok(())
}

// Only these two entries are owned by the installer. Never replace the EFI root.
fn commit(root: &Path, ready: &Path) -> Result<PathBuf> {
    let active = root.join("EFI");
    for dir in [&active, &active.join("BOOT"), &active.join("OC")] {
        if dir.try_exists()? && !plain(dir)?.is_dir() {
            return Err("EFI yolu klasör değil".into());
        }
    }
    if active.join(BOOT).try_exists()? && !plain(&active.join(BOOT))?.is_file() {
        return Err("Geçersiz BOOT hedefi".into());
    }
    fs::create_dir_all(active.join("BOOT"))?;
    let backup = tempfile::Builder::new()
        .prefix("HI-backup-")
        .tempdir_in(root)?;
    fs::create_dir(backup.path().join("BOOT"))?;
    let backup = backup.keep();
    let mut undo = vec![];
    let mut swap = |src: PathBuf, dst: PathBuf| -> Result<()> {
        if dst.try_exists()? {
            return Err("EFI hedefi değişti".into());
        }
        fs::rename(&src, &dst)?;
        undo.push((dst, src));
        Ok(())
    };
    let result = (|| -> Result<()> {
        for rel in ["OC", BOOT] {
            if active.join(rel).try_exists()? {
                swap(active.join(rel), backup.join(rel))?
            }
            swap(ready.join(rel), active.join(rel))?;
        }
        Ok(())
    })();
    if let Err(e) = result {
        let mut restored = true;
        for (src, dst) in undo.into_iter().rev() {
            if dst.exists() || fs::rename(src, dst).is_err() {
                restored = false
            }
        }
        let status = if restored {
            "Önceki durum geri yüklendi"
        } else {
            "Geri yükleme eksik. USB ile başlatın ve yedeği kontrol edin"
        };
        return Err(format!("{e} • {status} • {}", backup.display()).into());
    }
    Ok(backup)
}

#[derive(Clone, Copy)]
pub enum Job {
    Transfer,
    Update { core: bool, kexts: bool },
}

pub fn apply(
    source: &Volume,
    target: &Volume,
    job: Job,
    progress: impl Fn(&str),
) -> Result<String> {
    let check = || -> Result<()> {
        let list = volumes()?;
        source.check(&list)?;
        target.check(&list)?;
        match job {
            Job::Transfer if source.usb && !target.usb && source.root != target.root => Ok(()),
            Job::Update { core, kexts } if source == target && (core || kexts) => Ok(()),
            _ => Err("Geçersiz EFI kaynağı veya hedefi".into()),
        }
    };
    check()?;
    progress("EFI kopyası hazırlanıyor…");
    let work = tempfile::tempdir()?;
    let payload = work.path().join("EFI");
    stage(&source.root.join("EFI"), &payload)?;
    let catalog: Value = serde_json::from_str(include_str!("../catalog.json"))?;
    progress("OpenCore ve ocvalidate paketi doğrulanıyor…");
    let archive = package::download(&catalog["OpenCore"])?;
    let summary = match job {
        Job::Transfer => "USB EFI aktarıldı".to_string(),
        Job::Update { core, kexts } => {
            let changed = updates::refresh(
                &payload,
                &catalog,
                &archive,
                core,
                kexts,
                package::download,
                &progress,
            )?;
            if changed.is_empty() {
                return Ok("Seçili bileşenler katalogla güncel. EFI değiştirilmedi.".into());
            }
            format!("Güncellendi • {}", changed.join(", "))
        }
    };
    progress("ocvalidate ve etkin dosyalar denetleniyor…");
    validate(&payload, &archive)?;
    check()?;
    progress("Hedefte SHA-256 karşılaştırması yapılıyor…");
    let ready = tempfile::Builder::new()
        .prefix("HI-stage-")
        .tempdir_in(&target.root)?;
    stage(&payload, ready.path())?;
    check()?;
    let backup = commit(&target.root, ready.path())?;
    Ok(format!(
        "{summary}. Önceki dosyalar için yedek dizini: {}",
        backup.display()
    ))
}

#[cfg(test)]
mod tests;
