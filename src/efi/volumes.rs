// SPDX-License-Identifier: GPL-3.0-only
use super::*;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Volume {
    pub root: PathBuf,
    pub usb: bool,
    pub id: String,
}
impl Volume {
    pub fn label(&self) -> String {
        format!(
            "{}  •  {}  •  {}",
            if self.usb { "USB" } else { "ESP" },
            self.root.display(),
            self.id.split(" | ").next().unwrap_or_default()
        )
    }
    pub fn check(&self, list: &[Volume]) -> Result<()> {
        if !list.contains(self) || list.iter().filter(|v| v.root == self.root).count() != 1 {
            return Err(crate::lang::pick(
                "Bölüm değişti. EFI listesini yenileyin.",
                "Partition changed. Refresh the EFI list.",
            )
            .into());
        }
        Ok(())
    }
}

#[cfg(any(test, target_os = "linux"))]
fn linux(v: &Value) -> Vec<Volume> {
    let mut result = vec![];
    for d in crate::advisor::items(&v["blockdevices"]) {
        if d["type"] != "disk" {
            continue;
        }
        let usb = d["tran"] == "usb";
        for p in crate::advisor::items(&d["children"]) {
            if p["type"] != "part" || p["fstype"] != "vfat" || p["fsver"] != "FAT32" {
                continue;
            }
            if !usb
                && (p["ro"] != false
                    || d["ro"] != false
                    || !p["parttype"].as_str().is_some_and(|s| {
                        s.eq_ignore_ascii_case("c12a7328-f81f-11d2-ba4b-00a0c93ec93b")
                    }))
            {
                continue;
            }
            let (Some(path), Some(uuid), Some(mount)) = (
                p["path"].as_str(),
                p["uuid"].as_str(),
                p["mountpoint"].as_str(),
            ) else {
                continue;
            };
            if mount.starts_with('/') && mount != "/" && !uuid.is_empty() {
                result.push(Volume {
                    root: mount.into(),
                    usb,
                    id: format!(
                        "{path} · {uuid} · {}",
                        d["model"].as_str().unwrap_or_default().trim()
                    ),
                });
            }
        }
    }
    result
}

pub fn volumes() -> Result<Vec<Volume>> {
    #[cfg(windows)]
    let out=crate::command("powershell.exe").args(["-NoProfile","-NonInteractive","-Command",r#"
$ErrorActionPreference='Stop'
[Console]::OutputEncoding=[Text.UTF8Encoding]::new($false)
$fat=@(Get-CimInstance Win32_Volume -Filter "FileSystem='FAT32'")
$list=@(foreach ($p in Get-Partition) {
    $d=Get-Disk -Number $p.DiskNumber
    $usb=$d.BusType -eq 'USB'
    if (!$usb -and ($p.GptType -ne '{c12a7328-f81f-11d2-ba4b-00a0c93ec93b}' -or $d.IsReadOnly -or $p.IsReadOnly)) {continue}
    if ($d.IsOffline -or $p.IsOffline) {continue}
    $matchesForPartition=@($fat | Where-Object { $p.AccessPaths -contains $_.DeviceID })
    if ($matchesForPartition.Count -ne 1) { continue }
    $v=$matchesForPartition[0]
    $root=if ($p.DriveLetter) {"$($p.DriveLetter):\"} else {$v.DeviceID}
    if ($root -and $v.DeviceID) {
        @{root=$root;usb=$usb;id="Disk $($d.Number) / $($p.PartitionNumber) · $($d.FriendlyName) · $($v.SerialNumber) | $($v.DeviceID)"}
    }
})
ConvertTo-Json -InputObject $list -Compress
"#]).output()?;
    #[cfg(target_os = "linux")]
    let out = crate::command("lsblk")
        .args([
            "-J",
            "-o",
            "NAME,TYPE,TRAN,MODEL,PATH,FSTYPE,FSVER,PARTTYPE,UUID,MOUNTPOINT,RO",
        ])
        .output()?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).to_string().into());
    }
    let data: Value = serde_json::from_slice(&out.stdout)?;
    #[cfg(windows)]
    let result = crate::advisor::items(&data)
        .iter()
        .filter_map(|row| {
            Some(Volume {
                root: row["root"].as_str()?.into(),
                id: row["id"].as_str()?.to_owned(),
                usb: row["usb"].as_bool()?,
            })
        })
        .collect();
    #[cfg(target_os = "linux")]
    let result = linux(&data);
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_mounted_usb_or_esp() {
        let mut v = serde_json::json!({"blockdevices":[{"type":"disk","ro":false,"tran":"sata","children":[{"type":"part","path":"/dev/sda1","ro":false,"fstype":"vfat","fsver":"FAT32","mountpoint":"/boot/efi","uuid":"F00D"}]}]});
        assert!(linux(&v).is_empty());
        v["blockdevices"][0]["children"][0]["parttype"] =
            "c12a7328-f81f-11d2-ba4b-00a0c93ec93b".into();
        let esp = linux(&v).remove(0);
        assert!(!esp.usb);
        v["blockdevices"][0]["tran"] = "usb".into();
        assert!(linux(&v)[0].usb);
        assert!(esp.check(&linux(&v)).is_err());
        v["blockdevices"][0]["children"][0]["mountpoint"] = Value::Null;
        assert!(linux(&v).is_empty());
    }
}
