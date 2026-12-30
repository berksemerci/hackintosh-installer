// SPDX-License-Identifier: GPL-3.0-only
use super::*;
use crate::package::digest;
use serde_json::json;
fn sample() -> Value {
    let name = "hackintosh-installer-1.10.0-windows-x86_64.zip";
    let asset = |file: &str| json!({"name":file,"browser_download_url":format!("{BASE}/v1.10.0/{file}"),"digest":format!("sha256:{}",digest(b"sample"))});
    json!({"draft":false,"prerelease":false,"tag_name":"v1.10.0","assets":[asset(name),asset(&format!("{name}.sha256"))]})
}
#[test]
fn only_newer_stable_releases_for_the_right_platform() -> Result<()> {
    let mut v = sample();
    let current = Version::parse("1.9.0")?;
    let release = read_release(&v, &current, true)?.unwrap();
    assert_eq!(release.version, Version::parse("1.10.0")?);
    assert!(read_release(&v, &release.version, true)?.is_none());
    assert!(read_release(&v, &Version::parse("2.0.0")?, true)?.is_none());
    assert!(read_release(&v, &current, false).is_err());
    for key in ["draft", "prerelease"] {
        v[key] = true.into();
        assert!(read_release(&v, &current, true)?.is_none());
        v[key] = false.into();
    }
    v["tag_name"] = "v2.0.0-beta.1".into();
    assert!(read_release(&v, &current, true)?.is_none());
    Ok(())
}
#[test]
fn refuses_foreign_assets_and_missing_hashes() -> Result<()> {
    let current = Version::parse("1.0.0")?;
    for field in ["browser_download_url", "digest"] {
        let mut v = sample();
        v["assets"][0][field] = "https://example.org/other.zip".into();
        assert!(read_release(&v, &current, true).is_err());
    }
    let mut v = sample();
    v["assets"].as_array_mut().unwrap().pop();
    assert!(read_release(&v, &current, true).is_err());
    Ok(())
}
#[test]
fn both_digests_and_the_filename_are_required() -> Result<()> {
    let mut r = read_release(&sample(), &Version::parse("1.0.0")?, true)?.unwrap();
    let sum = format!("{}  {}\n", digest(b"sample"), r.file);
    r.checksum_digest = digest(sum.as_bytes());
    r.verify(sum.as_bytes(), b"sample")?;
    assert!(r.verify(sum.as_bytes(), b"changed").is_err());
    assert!(r.verify(b"changed", b"sample").is_err());
    let wrong = format!("{}  other.zip", r.digest);
    r.checksum_digest = digest(wrong.as_bytes());
    assert!(r.verify(wrong.as_bytes(), b"sample").is_err());
    Ok(())
}
#[test]
fn extraction_uses_only_the_expected_binary() -> Result<()> {
    let v = Version::parse("1.2.3")?;
    let mut zip = zip::ZipWriter::new(Cursor::new(vec![]));
    let mut exe = [0; 128];
    exe[..2].copy_from_slice(b"MZ");
    zip.start_file(
        "hackintosh-installer-1.2.3-windows-x86_64/hackintosh-installer.exe",
        zip::write::SimpleFileOptions::default(),
    )?;
    zip.write_all(&exe)?;
    let bytes = zip.finish()?.into_inner();
    assert_eq!(extract(&bytes, &v, true)?, exe);
    assert!(extract(&bytes, &Version::parse("1.2.2")?, true).is_err());
    let mut tar = tar::Builder::new(flate2::write::GzEncoder::new(
        vec![],
        flate2::Compression::fast(),
    ));
    let mut header = tar::Header::new_gnu();
    exe[..6].copy_from_slice(b"\x7fELF\x02\x01");
    exe[18] = 62;
    header.set_size(128);
    header.set_cksum();
    tar.append_data(
        &mut header,
        "hackintosh-installer-1.2.3-linux-x86_64/hackintosh-installer",
        &exe[..],
    )?;
    let bytes = tar.into_inner()?.finish()?;
    assert_eq!(extract(&bytes, &v, false)?, exe);
    assert!(extract(&bytes, &v, true).is_err());
    Ok(())
}
#[test]
#[ignore = "downloads the v0.9.0 release from GitHub"]
fn verify_real_packages_without_installing() -> Result<()> {
    let json = serde_json::from_slice(&fetch(
        "https://api.github.com/repos/berksemerci/hackintosh-installer/releases/tags/v0.9.0",
        2 * 1024 * 1024,
    )?)?;
    for windows in [false, true] {
        let r = read_release(&json, &Version::parse("0.8.0")?, windows)?.unwrap();
        let url = format!("{BASE}/v{}/{}", r.version, r.file);
        let sum = fetch(&format!("{url}.sha256"), 4096)?;
        let bytes = fetch(&url, 64 * 1024 * 1024)?;
        r.verify(&sum, &bytes)?;
        let exe = extract(&bytes, &r.version, windows)?;
        assert!(exe.len() > 1024 * 1024);
        assert!(r.download().is_err());
    }
    Ok(())
}
