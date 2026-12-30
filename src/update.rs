// SPDX-License-Identifier: GPL-3.0-only
use crate::{Result, Value, lang::pick, package};
use semver::Version;
use std::io::{Cursor, Read, Write};

const API: &str = "https://api.github.com/repos/berksemerci/hackintosh-installer/releases/latest";
const BASE: &str = "https://github.com/berksemerci/hackintosh-installer/releases/download";
const MAX_BINARY: u64 = 128 * 1024 * 1024;

#[derive(Debug, Clone)]
pub struct Release {
    pub version: Version,
    file: String,
    digest: String,
    checksum_digest: String,
}
fn invalid() -> &'static str {
    pick(
        "Sürüm veya paket doğrulanamadı. Uygulama değiştirilmedi.",
        "Release or package verification failed. The app was not changed.",
    )
}
fn read_release(json: &Value, current: &Version, windows: bool) -> Result<Option<Release>> {
    if json["draft"] != false || json["prerelease"] != false {
        return Ok(None);
    }
    let tag = json["tag_name"]
        .as_str()
        .and_then(|s| s.strip_prefix('v'))
        .ok_or_else(invalid)?;
    let version = Version::parse(tag)?;
    if !version.pre.is_empty()
        || !version.build.is_empty()
        || version.cmp_precedence(current).is_le()
    {
        return Ok(None);
    }
    let suffix = if windows {
        "windows-x86_64.zip"
    } else {
        "linux-x86_64.tar.gz"
    };
    let file = format!("hackintosh-installer-{version}-{suffix}");
    let hash = |name: &str| -> Result<String> {
        let mut assets = json["assets"]
            .as_array()
            .ok_or_else(invalid)?
            .iter()
            .filter(|a| a["name"] == name);
        let asset = assets.next().ok_or_else(invalid)?;
        if assets.next().is_some()
            || asset["browser_download_url"] != format!("{BASE}/v{version}/{name}")
        {
            return Err(invalid().into());
        }
        let digest = asset["digest"]
            .as_str()
            .and_then(|s| s.strip_prefix("sha256:"))
            .filter(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
            .ok_or_else(invalid)?;
        Ok(digest.to_ascii_lowercase())
    };
    Ok(Some(Release {
        digest: hash(&file)?,
        checksum_digest: hash(&format!("{file}.sha256"))?,
        version,
        file,
    }))
}
fn fetch(url: &str, limit: usize) -> Result<Vec<u8>> {
    #[cfg(windows)]
    let curl = std::path::PathBuf::from(std::env::var_os("SystemRoot").ok_or_else(invalid)?)
        .join(r"System32\curl.exe");
    #[cfg(not(windows))]
    let curl = "/usr/bin/curl";
    let mut child = crate::command(curl)
        .args([
            "-q",
            "-fsSL",
            "--proto",
            "=https",
            "--proto-redir",
            "=https",
            "--connect-timeout",
            "10",
            "--max-time",
            "120",
            "--user-agent",
            concat!("Hackintosh-Installer/", env!("CARGO_PKG_VERSION")),
            "--max-filesize",
            &limit.to_string(),
            url,
        ])
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()?;
    let mut bytes = vec![];
    let result = child
        .stdout
        .take()
        .ok_or_else(invalid)?
        .take(limit as u64 + 1)
        .read_to_end(&mut bytes);
    let status = child.wait()?;
    result?;
    if !status.success() || bytes.len() > limit {
        return Err(pick(
            "GitHub indirmesi başarısız. Bağlantıyı ve curl kurulumunu kontrol edin.",
            "GitHub download failed. Check your connection and curl installation.",
        )
        .into());
    }
    Ok(bytes)
}
pub fn check() -> Result<Option<Release>> {
    let json = serde_json::from_slice(&fetch(API, 2 * 1024 * 1024)?)?;
    read_release(
        &json,
        &Version::parse(env!("CARGO_PKG_VERSION"))?,
        cfg!(windows),
    )
}
fn extract(data: &[u8], version: &Version, windows: bool) -> Result<Vec<u8>> {
    let mut output = vec![];
    let mut copy = |r: &mut dyn Read| -> Result<()> {
        if !output.is_empty() {
            return Err(invalid().into());
        }
        r.take(MAX_BINARY + 1).read_to_end(&mut output)?;
        if output.len() < 64 || output.len() as u64 > MAX_BINARY {
            return Err(invalid().into());
        }
        Ok(())
    };
    if windows {
        let path =
            format!("hackintosh-installer-{version}-windows-x86_64/hackintosh-installer.exe");
        let mut zip = zip::ZipArchive::new(Cursor::new(data))?;
        for i in 0..zip.len() {
            let mut entry = zip.by_index(i)?;
            if entry.name() == path && entry.is_file() {
                copy(&mut entry)?
            }
        }
        if !output.starts_with(b"MZ") {
            return Err(invalid().into());
        }
    } else {
        let path = format!("hackintosh-installer-{version}-linux-x86_64/hackintosh-installer");
        let decoder = flate2::read::GzDecoder::new(data).take(MAX_BINARY * 2);
        let mut tar = tar::Archive::new(decoder);
        for entry in tar.entries()? {
            let mut entry = entry?;
            if entry.path_bytes().as_ref() == path.as_bytes()
                && entry.header().entry_type().is_file()
            {
                copy(&mut entry)?
            }
        }
        if !output.starts_with(b"\x7fELF\x02\x01") || output[18..20] != [62, 0] {
            return Err(invalid().into());
        }
    }
    Ok(output)
}
impl Release {
    fn verify(&self, checksum: &[u8], archive: &[u8]) -> Result<()> {
        package::verify(checksum, &self.checksum_digest)?;
        if std::str::from_utf8(checksum)?.trim() != format!("{}  {}", self.digest, self.file) {
            return Err(invalid().into());
        }
        package::verify(archive, &self.digest)
    }
    pub fn download(&self) -> Result<tempfile::TempPath> {
        if std::env::consts::ARCH != "x86_64"
            || self.version <= Version::parse(env!("CARGO_PKG_VERSION"))?
        {
            return Err(invalid().into());
        }
        let url = format!("{BASE}/v{}/{}", self.version, self.file);
        let checksum = fetch(&format!("{url}.sha256"), 4096)?;
        let bytes = fetch(&url, 64 * 1024 * 1024)?;
        self.verify(&checksum, &bytes)?;
        let exe = extract(&bytes, &self.version, cfg!(windows))?;
        let mut staged = tempfile::NamedTempFile::new()?;
        staged.write_all(&exe)?;
        staged.as_file().sync_all()?;
        Ok(staged.into_temp_path())
    }
}

#[cfg(test)]
mod tests;
