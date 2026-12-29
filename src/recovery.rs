// SPDX-License-Identifier: GPL-3.0-only
use crate::{Result, Value, fs, package};
use std::{
    io::Read,
    path::Path,
    process::{Command, Stdio},
};

pub const DIR: &str = "com.apple.recovery.boot";
pub const FILES: [&str; 2] = ["BaseSystem.chunklist", "BaseSystem.dmg"];

// OpenCore 1.0.8 Utilities/macrecovery/recovery_urls.txt
fn profile(v: &str) -> Result<(&'static str, &'static str, &'static str)> {
    let parts: Vec<_> = v.split('.').collect();
    crate::graphics::Version::parse(v)?;
    let zero = "00000000000000000";
    Ok(match *parts.get(..2).ok_or("Geçersiz macOS sürümü")? {
        ["10", "13"] => ("Mac-7BA5B2D9E42DDD94", "00000000000J80300", "default"),
        ["10", "14"] => ("Mac-7BA5B2DFE22DDD8C", "00000000000KXPG00", "default"),
        ["10", "15"] => ("Mac-00BE6ED71E35EB86", zero, "default"),
        ["11", _] => ("Mac-2BD1B31983FE1663", zero, "default"),
        ["12", _] => ("Mac-E43C1C25D4880AD6", zero, "default"),
        ["13", _] => ("Mac-B4831CEBD52A0C4C", zero, "default"),
        ["14", _] => ("Mac-827FAC58A8FDFA22", zero, "default"),
        ["15", _] => ("Mac-7BA5B2D9E42DDD94", zero, "default"),
        ["26", _] => ("Mac-CFF7D910A743CAAF", zero, "latest"),
        _ => return Err("Recovery hedefi desteklenmiyor".into()),
    })
}

pub fn archive(root: &Path) -> Result<Vec<u8>> {
    let catalog: Value = serde_json::from_str(include_str!("../catalog.json"))?;
    let oc = &catalog["OpenCore"];
    let path = root.join("OpenCore.zip");
    let bytes = if path.exists() {
        fs::read(path)?
    } else {
        package::download(oc)?
    };
    package::verify(&bytes, oc["sha256"].as_str().ok_or("OpenCore SHA-256")?)?;
    Ok(bytes)
}

fn python() -> Result<Command> {
    for (exe, flags) in [("py", &["-3"][..]), ("python3", &[]), ("python", &[])] {
        if !cfg!(windows) && exe == "py" {
            continue;
        }
        let mut cmd = crate::command(exe);
        cmd.args(flags).arg("-I");
        if cmd
            .arg("-c")
            .arg("import sys;sys.exit(sys.version_info < (3,8))")
            .output()
            .is_ok_and(|o| o.status.success())
        {
            let mut cmd = crate::command(exe);
            cmd.args(flags).arg("-I");
            return Ok(cmd);
        }
    }
    Err("Recovery için Python 3.8 veya daha yenisini PATH üzerine kurun.".into())
}

pub fn run(root: &Path, oc: &[u8], download: bool) -> Result<()> {
    let report: Value = serde_json::from_slice(&fs::read(root.join("report.json"))?)?;
    let v = report["target_macos"]
        .as_str()
        .ok_or("Önce macOS hedefi belirleyin.")?;
    let (board, mlb, os) = profile(v)?;
    let dest = root.join(DIR);
    if download && dest.try_exists()? {
        return Err("Recovery dizini zaten var. Üzerine yazılmadı.".into());
    }
    if download && fs2::available_space(root)? < 2_147_483_648 {
        return Err("Recovery için 2 GiB boş alan gerekli.".into());
    }
    let mut cmd = python()?;
    let temp = tempfile::tempdir_in(root)?;
    let tmp = temp.path().canonicalize()?;
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(oc))?;
    let mut script = Vec::new();
    zip.by_name("Utilities/macrecovery/macrecovery.py")?
        .read_to_end(&mut script)?;
    fs::write(tmp.join("macrecovery.py"), script)?;
    cmd.current_dir(&tmp).stdout(Stdio::null()).arg("-c");
    if download {
        cmd.arg("import runpy,socket,sys;socket.setdefaulttimeout(90);sys.argv[0]='macrecovery.py';runpy.run_path('macrecovery.py',run_name='__main__')")
            .args(["-b",board,"-m",mlb,"-os",os,"-n","BaseSystem","-o",DIR,"download"]);
    } else {
        cmd.arg("import runpy,sys;runpy.run_path('macrecovery.py')['verify_image'](sys.argv[1],sys.argv[2])")
            .arg(dest.join(FILES[1]).canonicalize()?).arg(dest.join(FILES[0]).canonicalize()?);
    }
    let output = cmd.output()?;
    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr);
        return Err(format!(
            "Recovery {} başarısız. {}",
            if download {
                "indirme veya doğrulama"
            } else {
                "doğrulama"
            },
            err.lines()
                .last()
                .unwrap_or("DMG ve chunklist dosyalarını kontrol edin.")
        )
        .into());
    }
    if download {
        for file in FILES {
            if fs::metadata(tmp.join(DIR).join(file))?.len() == 0 {
                return Err("Eksik Recovery verisi".into());
            }
        }
        if dest.try_exists()? {
            return Err("Hedef kullanımda".into());
        }
        fs::rename(tmp.join(DIR), dest)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "requires target/OpenCore.zip and Python 3"]
    fn damaged_recovery_is_rejected() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        fs::write(root.join("report.json"), br#"{"target_macos":"14.0.0"}"#).unwrap();
        fs::create_dir(root.join(DIR)).unwrap();
        for name in FILES {
            fs::write(root.join(DIR).join(name), b"damaged").unwrap();
        }
        let zip = fs::read("target/OpenCore.zip").unwrap();
        let err = run(root, &zip, false).unwrap_err();
        assert!(
            err.to_string().contains("Recovery doğrulama başarısız"),
            "{err}"
        );
    }
    #[test]
    fn mappings() {
        for (_, v) in crate::advisor::SYSTEMS {
            let (board, mlb, os) = profile(v).unwrap();
            assert!(board.starts_with("Mac-"));
            assert_eq!(mlb.len(), 17);
            assert_eq!(os == "latest", v == "26.0");
        }
        assert!(profile("not-a-version").is_err());
    }
}
