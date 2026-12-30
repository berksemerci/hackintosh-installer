// SPDX-License-Identifier: GPL-3.0-only
#[cfg(any(test, target_os = "linux"))]
use crate::Value;
use crate::{Result, fs, package};
use fatfs::{FatType, FileSystem, FormatVolumeOptions, FsOptions};
use fscommon::{BufStream, StreamSlice};
use sha2::{Digest, Sha256};
use std::{
    io::{self, Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
};

const MIB: u64 = 1024 * 1024;
type Files = Vec<(String, PathBuf)>;
pub mod format;

fn collect(src: &Path, prefix: &str, out: &mut Files) -> Result<()> {
    if fs::symlink_metadata(src)?.is_symlink() {
        return Err(crate::lang::pick(
            "EFI içinde bağlantı kullanılamaz",
            "Links are not allowed in EFI",
        )
        .into());
    }
    for entry in fs::read_dir(src)? {
        let e = entry?;
        let name = e
            .file_name()
            .into_string()
            .map_err(|_| crate::lang::pick("Dosya adı UTF-8 değil", "Filename is not UTF-8"))?;
        if name.to_ascii_lowercase().ends_with(".dmg")
            || name.to_ascii_lowercase().ends_with(".chunklist")
        {
            return Err(crate::lang::pick(
                "Disk görüntüleri EFI paketine alınamaz.",
                "Disk images are not allowed in EFI packages.",
            )
            .into());
        }
        if name.starts_with('.') {
            continue;
        }
        if name.contains(['\\', ':', '*', '?', '"', '<', '>', '|']) || name.ends_with([' ', '.']) {
            return Err(
                crate::lang::pick("FAT32 için geçersiz ad", "Invalid FAT32 filename").into(),
            );
        }
        let rel = format!("{prefix}/{name}");
        let t = e.file_type()?;
        if t.is_dir() {
            collect(&e.path(), &rel, out)?
        } else if t.is_file() {
            out.push((rel, e.path()));
        } else {
            return Err(crate::lang::pick(
                "Yalnız normal dosyalar kullanılabilir",
                "Only regular files are allowed",
            )
            .into());
        }
    }
    Ok(())
}

fn manifest(root: &Path) -> Result<Files> {
    let mut files = Vec::new();
    collect(&root.join("EFI"), "EFI", &mut files)?;
    for path in [
        "EFI/BOOT/BOOTx64.efi",
        "EFI/OC/OpenCore.efi",
        "EFI/OC/config.plist",
        "EFI/OC/Drivers/OpenRuntime.efi",
        "EFI/OC/Drivers/OpenHfsPlus.efi",
    ] {
        if !files.iter().any(|f| f.0 == path) {
            return Err(crate::local_format!("Eksik: {path}", "Missing: {path}").into());
        }
    }
    let mut names = std::collections::HashSet::new();
    for (name, path) in &files {
        let meta = fs::symlink_metadata(path)?;
        if !meta.is_file() || meta.len() > u32::MAX as u64 || !names.insert(name.to_lowercase()) {
            return Err(crate::local_format!(
                "Geçersiz veya yinelenen dosya: {name}",
                "Invalid or duplicate file: {name}"
            )
            .into());
        }
    }
    Ok(files)
}

fn digest(mut reader: impl Read) -> Result<[u8; 32]> {
    let mut h = Sha256::new();
    let mut buf = vec![0; 128 * 1024];
    loop {
        let n = reader.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(h.finalize().into())
}
pub(crate) fn verify(path: &Path, reader: impl Read) -> Result<()> {
    if digest(fs::File::open(path)?)? != digest(reader)? {
        return Err(crate::local_format!(
            "Yazma doğrulanamadı: {}",
            "Write verification failed: {}",
            path.display()
        )
        .into());
    }
    Ok(())
}

fn image(files: &Files, dest: &Path, size: u64) -> Result<()> {
    if !dest
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("img"))
        || dest.try_exists()?
    {
        return Err(
            crate::lang::pick("Yeni bir .img dosyası seçin.", "Choose a new .img file.").into(),
        );
    }
    let dir = dest
        .parent()
        .filter(|d| !d.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    if fs2::available_space(dir)? < size {
        return Err(crate::lang::pick(
            "Görüntü için yeterli boş alan yok.",
            "Not enough space for the image.",
        )
        .into());
    }
    let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
    let file = tmp.as_file_mut();
    file.set_len(size)?;
    // MBR, one active FAT32 LBA partition aligned at 1 MiB.
    let mut mbr = [0u8; 512];
    mbr[446..454].copy_from_slice(&[0x80, 0x20, 0x21, 0, 0x0c, 0xfe, 0xff, 0xff]);
    mbr[454..458].copy_from_slice(&2048u32.to_le_bytes());
    mbr[458..462].copy_from_slice(&(((size - MIB) / 512) as u32).to_le_bytes());
    mbr[510..].copy_from_slice(&[0x55, 0xaa]);
    file.write_all(&mbr)?;
    let mut partition = StreamSlice::new(&mut *file, MIB, size)?;
    fatfs::format_volume(
        &mut partition,
        FormatVolumeOptions::new()
            .fat_type(FatType::Fat32)
            .volume_label(*b"OPENCORE   "),
    )?;
    // Keep BPB_HiddSec consistent in both FAT32 boot sectors.
    for offset in [28, 6 * 512 + 28] {
        partition.seek(SeekFrom::Start(offset))?;
        partition.write_all(&2048u32.to_le_bytes())?;
    }
    partition.rewind()?;
    let volume = FileSystem::new(BufStream::new(partition), FsOptions::new())?;
    for (name, src) in files {
        let mut parent = volume.root_dir();
        let mut parts = name.split('/').peekable();
        while let Some(part) = parts.next() {
            if parts.peek().is_some() {
                parent = parent.create_dir(part)?;
            } else {
                let mut dst = parent.create_file(part)?;
                io::copy(&mut fs::File::open(src)?, &mut dst)?;
                dst.flush()?;
            }
        }
    }
    volume.unmount()?;
    file.sync_all()?;
    let check = FileSystem::new(
        BufStream::new(StreamSlice::new(file, MIB, size)?),
        FsOptions::new(),
    )?;
    if check.fat_type() != FatType::Fat32 {
        return Err(crate::lang::pick("FAT32 doğrulanamadı", "FAT32 verification failed").into());
    }
    for (name, src) in files {
        verify(src, check.root_dir().open_file(name)?)?;
    }
    check.unmount()?;
    tmp.persist_noclobber(dest)?;
    Ok(())
}

#[cfg(windows)]
pub fn drives() -> Result<Vec<PathBuf>> {
    let script = r#"
$ErrorActionPreference='Stop'
Get-Disk | Where-Object { $_.BusType -eq 'USB' -and !$_.IsSystem -and !$_.IsBoot -and !$_.IsReadOnly } | Get-Partition | Where-Object { $_.DriveLetter -and !$_.IsSystem -and !$_.IsBoot } | Get-Volume | Where-Object FileSystem -eq 'FAT32' | ForEach-Object { "$($_.DriveLetter):\" }
"#;
    let o = crate::command("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .output()?;
    if !o.status.success() {
        return Err(
            crate::lang::pick("USB birimleri okunamadı", "Could not read USB volumes").into(),
        );
    }
    Ok(String::from_utf8(o.stdout)?
        .lines()
        .map(PathBuf::from)
        .collect())
}

#[cfg(any(test, target_os = "linux"))]
fn linux_drives(v: &Value) -> Vec<PathBuf> {
    let mut result = vec![];
    for dev in crate::advisor::items(&v["blockdevices"]) {
        if dev["tran"] != "usb" || dev["type"] != "disk" {
            continue;
        }
        let children = crate::advisor::items(&dev["children"]);
        if children.iter().any(|p| {
            matches!(
                p["mountpoint"].as_str(),
                Some("/" | "/boot" | "/boot/efi" | "/home" | "/efi")
            )
        }) {
            continue;
        }
        for p in children {
            if p["type"] == "part"
                && p["fstype"] == "vfat"
                && p["fsver"] == "FAT32"
                && p["ro"] == false
                && let Some(path) = p["mountpoint"].as_str()
                && path.starts_with('/')
            {
                result.push(path.into());
            }
        }
    }
    result
}

#[cfg(target_os = "linux")]
pub fn drives() -> Result<Vec<PathBuf>> {
    let o = crate::command("lsblk")
        .args(["-J", "-o", "NAME,TYPE,TRAN,FSTYPE,FSVER,MOUNTPOINT,RO"])
        .output()?;
    if !o.status.success() {
        return Err(
            crate::lang::pick("lsblk ile USB taranamadı", "USB scan with lsblk failed").into(),
        );
    }
    Ok(linux_drives(&serde_json::from_slice(&o.stdout)?))
}

fn copy_volume(files: &Files, dest: &Path) -> Result<()> {
    for entry in fs::read_dir(dest)? {
        let name = entry?.file_name().to_string_lossy().to_ascii_lowercase();
        if name == "efi" {
            return Err(crate::lang::pick(
                "Mevcut EFI klasörü korunuyor. Boş bir USB seçin.",
                "Existing EFI folder protected. Select an empty USB.",
            )
            .into());
        }
    }
    let temp = tempfile::tempdir_in(dest)?;
    for (name, src) in files {
        let dst = temp.path().join(name);
        fs::create_dir_all(dst.parent().ok_or(crate::lang::pick("Klasör", "Folder"))?)?;
        let mut f = fs::File::create_new(&dst)?;
        io::copy(&mut fs::File::open(src)?, &mut f)?;
        f.sync_all()?;
        drop(f);
        verify(src, fs::File::open(dst)?)?;
    }
    {
        let name = "EFI";
        if dest.join(name).try_exists()? {
            return Err(crate::lang::pick("Hedef değişti", "Target changed").into());
        }
        fs::rename(temp.path().join(name), dest.join(name))?;
    }
    Ok(())
}

fn validated(root: &Path) -> Result<(Files, u64)> {
    let files = manifest(root)?;
    let oc = package::archive(root)?;
    crate::efi::validate(&root.join("EFI"), &oc)?;
    let mut needed = 64 * MIB;
    for (_, src) in &files {
        needed += fs::metadata(src)?.len();
    }
    Ok((files, needed))
}

pub fn build(root: &Path, dest: &Path, usb: bool, progress: impl Fn(&str)) -> Result<()> {
    progress(crate::lang::pick(
        "EFI ve etkin bileşenler doğrulanıyor…",
        "Verifying EFI and enabled components…",
    ));
    let (files, needed) = validated(root)?;
    progress(crate::lang::pick(
        "Dosyalar yazılıyor ve SHA-256 ile karşılaştırılıyor…",
        "Writing files and comparing SHA-256 hashes…",
    ));
    if usb {
        if !drives()?.contains(&dest.to_owned()) {
            return Err(crate::lang::pick(
                "Bağlı bir FAT32 USB bölümünün kökünü seçin.",
                "Choose the root of a mounted FAT32 USB partition.",
            )
            .into());
        }
        if fs2::available_space(dest)? < needed {
            return Err(crate::lang::pick("USB alanı yetersiz", "Insufficient USB space").into());
        }
        copy_volume(&files, dest)
    } else {
        let size = needed.div_ceil(128 * MIB) * 128 * MIB;
        image(&files, dest, size)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn usb_only() {
        let mut v = serde_json::json!({"blockdevices":[{"tran":"usb","type":"disk","children":[{"type":"part","fstype":"vfat","fsver":"FAT32","ro":false,"mountpoint":"/media/test"}]}]});
        assert_eq!(linux_drives(&v).len(), 1);
        v["blockdevices"][0]["tran"] = serde_json::json!("sata");
        assert!(linux_drives(&v).is_empty());
    }
    #[test]
    fn fat_and_mounted_copy() -> Result<()> {
        let t = tempfile::tempdir()?;
        let base = t.path();
        let src = base.join("sample");
        fs::write(&src, b"test content")?;
        let files = vec![
            ("EFI/BOOT/BOOTx64.efi".into(), src.clone()),
            ("EFI/OC/OpenCore.efi".into(), src),
        ];
        let img = base.join("test.img");
        image(&files, &img, 128 * MIB)?;
        let mut head = [0u8; 512];
        fs::File::open(&img)?.read_exact(&mut head)?;
        assert_eq!(&head[510..], &[85, 170]);
        assert_eq!(head[450], 12);
        assert!(image(&files, &img, 128 * MIB).is_err());
        copy_volume(&files, base)?;
        assert!(copy_volume(&files, base).is_err());
        assert_eq!(
            fs::read(base.join("EFI/BOOT/BOOTx64.efi"))?,
            b"test content"
        );
        Ok(())
    }
}
