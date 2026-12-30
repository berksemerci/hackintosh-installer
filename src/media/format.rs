// SPDX-License-Identifier: GPL-3.0-only
use super::*;
use crate::Value;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Disk {
    id: String,
    model: String,
    serial: String,
    path: String,
    bytes: u64,
}
impl Disk {
    fn parse(v: &Value) -> Option<Self> {
        let field = |key: &str| {
            v[key]
                .as_str()
                .filter(|s| !s.trim().is_empty() && !s.chars().any(char::is_control))
                .map(str::to_owned)
        };
        let bytes = v["bytes"].as_u64()?;
        if !(1024 * MIB..=2 * 1024 * 1024 * MIB).contains(&bytes) {
            return None;
        }
        Some(Self {
            id: field("id")?,
            model: field("model")?,
            serial: field("serial")?,
            path: field("path")?,
            bytes,
        })
    }
    pub fn code(&self) -> String {
        let hash = Sha256::digest(format!("{self:?}"));
        format!(
            "SIL-{:02X}{:02X}{:02X}{:02X}",
            hash[0], hash[1], hash[2], hash[3]
        )
    }
    pub fn label(&self) -> String {
        format!(
            "{}  •  {:.1} GiB  •  Disk {}  •  SN {}",
            self.model,
            self.bytes as f64 / (1024 * MIB) as f64,
            self.id,
            self.serial
        )
    }
    fn check(&self, list: &[Disk], code: &str, required: u64) -> Result<()> {
        if code != self.code()
            || list
                .iter()
                .filter(|d| d.id == self.id || d.serial == self.serial)
                .count()
                != 1
            || !list.contains(self)
        {
            return Err(crate::lang::pick(
                "Silme kodu veya disk kimliği doğrulanamadı. Listeyi yenileyin.",
                "Erase code or disk identity check failed. Refresh the list.",
            )
            .into());
        }
        if required > self.bytes - 8 * MIB || required > 30 * 1024 * MIB {
            return Err(crate::lang::pick(
                "USB kapasitesi veya bölüm sınırı yetersiz.",
                "Insufficient USB capacity or partition size.",
            )
            .into());
        }
        Ok(())
    }
}

#[cfg(any(test, target_os = "linux"))]
fn linux_disk(d: &Value) -> Option<Disk> {
    fn idle(d: &Value) -> bool {
        d["ro"] == false
            && d["mountpoints"]
                .as_array()
                .is_some_and(|a| a.iter().all(Value::is_null))
            && d.get("children").is_none_or(|c| {
                c.as_array()
                    .is_some_and(|a| a.iter().all(|p| p["type"] == "part" && idle(p)))
            })
    }
    let path = d["path"].as_str()?;
    let suffix = path.strip_prefix("/dev/sd")?;
    if suffix.is_empty()
        || !suffix.bytes().all(|c| c.is_ascii_lowercase())
        || d["tran"] != "usb"
        || d["type"] != "disk"
        || d["rm"] != true
        || d["log-sec"] != 512
        || !idle(d)
    {
        return None;
    }
    Disk::parse(
        &serde_json::json!({"id":path,"model":d["model"],"serial":d["serial"],"bytes":d["size"],"path":d["maj:min"]}),
    )
}

#[cfg(windows)]
fn windows(action: &str) -> std::process::Command {
    let mut cmd = crate::command(
        PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_default())
            .join(r"System32\WindowsPowerShell\v1.0\powershell.exe"),
    );
    cmd.env("HI_ACTION", action).args([
        "-NoProfile",
        "-NonInteractive",
        "-Command",
        include_str!("windows.ps1"),
    ]);
    cmd
}

pub fn disks() -> Result<Vec<Disk>> {
    #[cfg(windows)]
    let out = windows("list").output()?;
    #[cfg(target_os = "linux")]
    let out = crate::command("lsblk")
        .args([
            "-Jbo",
            "NAME,PATH,TYPE,TRAN,MODEL,SERIAL,SIZE,RO,RM,MOUNTPOINTS,LOG-SEC,MAJ:MIN",
        ])
        .output()?;
    if !out.status.success() {
        return Err(crate::local_format!(
            "USB taraması başarısız: {}",
            "USB scan failed: {}",
            String::from_utf8_lossy(&out.stderr)
        )
        .into());
    }
    let v: Value = serde_json::from_slice(&out.stdout)?;
    #[cfg(windows)]
    let list = crate::advisor::items(&v)
        .iter()
        .filter_map(Disk::parse)
        .collect();
    #[cfg(target_os = "linux")]
    let list = crate::advisor::items(&v["blockdevices"])
        .iter()
        .filter_map(linux_disk)
        .collect();
    Ok(list)
}

pub fn prepare(root: &Path, disk: &Disk, code: &str, progress: impl Fn(&str)) -> Result<()> {
    disk.check(&disks()?, code, 0)?;
    progress(crate::lang::pick(
        "Silme öncesi EFI, sürücüler ve ocvalidate kontrol ediliyor…",
        "Checking EFI, drivers and ocvalidate before erasing…",
    ));
    let (files, needed) = validated(root)?;
    disk.check(&disks()?, code, needed)?;
    #[cfg(windows)]
    {
        let mut letters = vec![];
        for src in [
            root.to_owned(),
            std::env::current_exe()?,
            std::env::temp_dir(),
        ] {
            let canonical = src.canonicalize()?;
            let path = canonical
                .to_str()
                .ok_or(crate::lang::pick(
                    "Yerel sürücü gerekli",
                    "Local drive required",
                ))?
                .trim_start_matches(r"\\?\");
            if !path.as_bytes().first().is_some_and(u8::is_ascii_alphabetic)
                || !path[1..].starts_with(r":\")
            {
                return Err(crate::lang::pick(
                    "Taslak ve uygulama yerel bir diskte olmalı.",
                    "Keep the draft and application on local drives.",
                )
                .into());
            }
            letters.push(path[..1].to_owned());
        }
        progress(crate::lang::pick(
            "USB siliniyor • MBR ve etkin FAT32 bölümü oluşturuluyor…",
            "Erasing USB • Creating MBR and active FAT32 partition…",
        ));
        let out = windows("prepare")
            .env("HI_ID", &disk.id)
            .env("HI_PATH", &disk.path)
            .env("HI_SERIAL", &disk.serial)
            .env("HI_MODEL", &disk.model)
            .env("HI_SIZE", disk.bytes.to_string())
            .env("HI_PROTECT", letters.join(","))
            .output()?;
        if !out.status.success() {
            return Err(crate::local_format!(
                "USB hazırlanamadı. Yönetici yetkisini ve disk durumunu kontrol edin. {}",
                "USB preparation failed. Check administrator privileges and disk status. {}",
                String::from_utf8_lossy(&out.stderr)
            )
            .into());
        }
        let dest = PathBuf::from(String::from_utf8(out.stdout)?.trim());
        disk.check(&disks()?, code, needed)?;
        if !drives()?.contains(&dest) || fs2::available_space(&dest)? < needed {
            return Err(crate::lang::pick(
                "Yeni USB bölümü doğrulanamadı",
                "Could not verify the new USB partition",
            )
            .into());
        }
        progress(crate::lang::pick(
            "EFI kopyalanıyor, SHA-256 denetleniyor…",
            "Copying EFI and checking SHA-256…",
        ));
        copy_volume(&files, &dest)
    }
    #[cfg(target_os = "linux")]
    {
        use std::os::unix::fs::{FileTypeExt, MetadataExt, OpenOptionsExt};
        let temp = tempfile::tempdir()?;
        let img = temp.path().join("install.img");
        let size = needed.div_ceil(MIB).max(512) * MIB;
        disk.check(std::slice::from_ref(disk), code, size)?;
        progress(crate::lang::pick(
            "MBR ve FAT32 kurulum görüntüsü hazırlanıyor…",
            "Preparing the MBR and FAT32 installation image…",
        ));
        image(&files, &img, size)?;
        let mut dev = fs::OpenOptions::new()
            .read(true)
            .write(true)
            .custom_flags(libc::O_EXCL | libc::O_NOFOLLOW)
            .open(&disk.id)
            .map_err(|e| {
                crate::local_format!(
                    "USB kilitlenemedi. Bölümleri ayırın ve yazma iznini kontrol edin: {e}",
                    "Cannot lock USB. Unmount partitions and check write access: {e}"
                )
            })?;
        let meta = dev.metadata()?;
        let number = meta.rdev();
        if !meta.file_type().is_block_device()
            || disk.path != format!("{}:{}", libc::major(number), libc::minor(number))
            || dev.seek(SeekFrom::End(0))? != disk.bytes
        {
            return Err(crate::lang::pick("USB aygıtı değişti.", "USB device changed.").into());
        }
        disk.check(&disks()?, code, size)?;
        progress(crate::lang::pick(
            "USB siliniyor • MBR, FAT32 ve kurulum dosyaları yazılıyor…",
            "Erasing USB • Writing MBR, FAT32 and installation files…",
        ));
        flash(&mut fs::File::open(img)?, &mut dev)?;
        Ok(())
    }
}

#[cfg(any(test, target_os = "linux"))]
fn flash(src: &mut fs::File, dst: &mut fs::File) -> Result<()> {
    let len = src.metadata()?.len();
    if len < 2 * MIB || len + MIB > dst.seek(SeekFrom::End(0))? {
        return Err(crate::lang::pick("Disk boyutu uygun değil", "Invalid disk size").into());
    }
    src.rewind()?;
    let expected = digest(&mut *src)?;
    src.rewind()?;
    // Invalidate the old backup GPT. The image replaces the primary table.
    dst.seek(SeekFrom::End(-(MIB as i64)))?;
    dst.write_all(&vec![0; MIB as usize])?;
    dst.rewind()?;
    if io::copy(src, dst)? != len {
        return Err(crate::lang::pick("Eksik yazma", "Incomplete write").into());
    }
    dst.sync_all()?;
    dst.rewind()?;
    if digest(dst.take(len))? != expected {
        return Err(crate::lang::pick(
            "USB SHA-256 doğrulaması başarısız",
            "USB SHA-256 verification failed",
        )
        .into());
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[cfg(windows)]
    #[test]
    fn simulated_windows_storage() {
        assert!(
            crate::command("powershell.exe")
                .args([
                    "-NoProfile",
                    "-NonInteractive",
                    "-File",
                    "tests/usb-mock.ps1"
                ])
                .status()
                .unwrap()
                .success()
        );
    }
    fn usb() -> Value {
        json!({"path":"/dev/sdb","maj:min":"8:16","serial":"demo-123","model":"Mock","type":"disk","tran":"usb","log-sec":512,"size":4_000_000_000u64,"rm":true,"ro":false,"mountpoints":[null],"children":[{"type":"part","mountpoints":[null],"ro":false}]})
    }
    #[test]
    fn excludes_in_use_or_ambiguous_disks() {
        assert!(linux_disk(&usb()).is_some());
        for (k, v) in [
            ("path", json!("/dev/sda1")),
            ("serial", json!(" ")),
            ("ro", json!(true)),
            ("rm", json!(false)),
            ("log-sec", json!(4096)),
            ("tran", json!("sata")),
            ("mountpoints", json!(["/"])),
            ("mountpoints", Value::Null),
        ] {
            let mut disk = usb();
            disk[k] = v;
            assert!(linux_disk(&disk).is_none(), "{k}");
        }
        let mut d = usb();
        d["children"][0]["mountpoints"] = json!([null, "/boot/efi"]);
        assert!(linux_disk(&d).is_none());
        d["children"][0]["mountpoints"] = json!([null]);
        d["children"][0]["children"] = json!([{"type":"crypt"}]);
        assert!(linux_disk(&d).is_none());
    }
    #[test]
    fn code_bound_to_current_usb() {
        let d = linux_disk(&usb()).unwrap();
        let list = std::slice::from_ref(&d);
        let code = d.code();
        assert!(d.check(list, &code, 512 * MIB).is_ok());
        assert!(d.check(list, "", 0).is_err());
        assert!(d.check(list, &code, d.bytes).is_err());
        assert!(d.check(&[], &code, 0).is_err());
        assert!(d.check(&[d.clone(), d.clone()], &code, 0).is_err());
        let mut replacement = d.clone();
        replacement.serial.push('X');
        assert_ne!(replacement.code(), code);
        assert!(d.check(&[replacement], &code, 0).is_err());
    }
    #[test]
    fn virtual_usb_replaces_gpt_and_boot_files() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let src = dir.path().join("boot");
        fs::write(&src, b"UEFI fixture")?;
        let img = dir.path().join("media.img");
        let files = vec![
            ("EFI/BOOT/BOOTx64.efi".into(), src.clone()),
            ("EFI/OC/OpenCore.efi".into(), src),
        ];
        let size = 128 * MIB;
        image(&files, &img, size)?;
        let mut disk = tempfile::tempfile()?;
        disk.write_all(b"KEEP")?;
        let mut input = fs::File::open(img)?;
        assert!(flash(&mut input, &mut disk).is_err());
        disk.rewind()?;
        let mut marker = [0; 4];
        disk.read_exact(&mut marker)?;
        assert_eq!(&marker, b"KEEP");
        disk.set_len(size + 2 * MIB)?;
        disk.seek(SeekFrom::End(-512))?;
        disk.write_all(b"EFI PART")?;
        flash(&mut input, &mut disk)?;
        disk.seek(SeekFrom::End(-512))?;
        let mut gpt = [0; 8];
        disk.read_exact(&mut gpt)?;
        assert_eq!(gpt, [0; 8]);
        disk.rewind()?;
        let mut mbr = [0; 512];
        disk.read_exact(&mut mbr)?;
        assert_eq!((mbr[446], mbr[450]), (128, 12));
        assert_eq!(&mbr[454..458], &2048u32.to_le_bytes());
        let vol = FileSystem::new(
            BufStream::new(StreamSlice::new(disk, MIB, size)?),
            FsOptions::new(),
        )?;
        assert_eq!(vol.fat_type(), FatType::Fat32);
        for (name, src) in files {
            verify(&src, vol.root_dir().open_file(&name)?)?
        }
        vol.unmount()?;
        Ok(())
    }
}
