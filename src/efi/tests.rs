// SPDX-License-Identifier: GPL-3.0-only
use super::*;

#[test]
fn config_paths_stay_within_efi() {
    let root = Path::new("EFI/OC");
    for name in ["../boot", "C:/boot", r"Drivers\..\boot", "/root", ""] {
        assert!(relative(root, name).is_err());
    }
    assert_eq!(
        relative(root, r"Drivers\OpenRuntime.efi").unwrap(),
        root.join("Drivers/OpenRuntime.efi")
    );
}

fn fixture(efi: &Path, tag: &str) -> Result<()> {
    for p in [
        BOOT,
        CONFIG,
        "OC/ACPI/Custom.aml",
        "OC/Kexts/Custom.kext/Contents/Info.plist",
        "OC/.private",
    ] {
        let path = efi.join(p);
        fs::create_dir_all(path.parent().unwrap())?;
        fs::write(path, tag)?;
    }
    Ok(())
}

#[test]
fn transfer_preserves_other_loaders_and_backs_up_old_efi() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let root = tmp.path();
    let active = root.join("EFI");
    let src = root.join("usb/EFI");
    let ready = root.join("ready");
    fixture(&active, "previous")?;
    fixture(&src, "tested")?;
    fs::create_dir_all(active.join("Microsoft/Boot"))?;
    fs::write(active.join("Microsoft/Boot/bootmgfw.efi"), b"Windows")?;
    fs::write(active.join("BOOT/grubx64.efi"), b"Linux")?;
    stage(&src, &ready)?;
    let backup = commit(root, &ready)?;
    for name in [CONFIG, BOOT, "OC/ACPI/Custom.aml", "OC/.private"] {
        assert_eq!(fs::read_to_string(active.join(name))?, "tested");
        assert_eq!(fs::read_to_string(backup.join(name))?, "previous");
    }
    assert_eq!(
        fs::read(active.join("Microsoft/Boot/bootmgfw.efi"))?,
        b"Windows"
    );
    assert_eq!(fs::read(active.join("BOOT/grubx64.efi"))?, b"Linux");
    Ok(())
}

#[test]
fn rollback_after_second_swap_fails() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let root = tmp.path();
    let active = root.join("EFI");
    fixture(&active, "old")?;
    let ready = root.join("ready");
    fs::create_dir_all(ready.join("OC"))?;
    fs::write(ready.join(CONFIG), "new")?;
    assert!(commit(root, &ready).is_err());
    assert_eq!(fs::read(active.join(CONFIG))?, b"old");
    assert_eq!(fs::read(active.join(BOOT))?, b"old");
    Ok(())
}

#[test]
#[ignore = "requires pinned archives"]
fn upgrades_only_older_packages_and_keeps_settings() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let efi = tmp.path().join("EFI");
    let catalog: Value = serde_json::from_str(include_str!("../../catalog.json"))?;
    let oc = fs::read("target/OpenCore.zip")?;
    package::verify(&oc, catalog["OpenCore"]["sha256"].as_str().unwrap())?;
    package::extract("OpenCore", &oc, tmp.path())?;
    fixture(&efi, "custom")?;
    for (name, v) in [("Lilu", "1.0.0"), ("VirtualSMC", "9.0.0")] {
        let dir = efi.join(format!("OC/Kexts/{name}.kext/Contents"));
        fs::create_dir_all(&dir)?;
        fs::write(
            dir.join("Info.plist"),
            format!(
                r#"<?xml version="1.0"?><plist version="1.0"><dict><key>CFBundleShortVersionString</key><string>{v}</string></dict></plist>"#
            ),
        )?;
    }
    let run = || {
        updates::refresh(
            &efi,
            &catalog,
            &oc,
            true,
            true,
            |entry| {
                assert_eq!(entry, &catalog["Lilu"]);
                Ok(fs::read("target/Lilu.zip")?)
            },
            |_: &str| {},
        )
    };
    assert_eq!(run()?.len(), 2);
    assert!(fs::read(efi.join(BOOT))?.starts_with(b"MZ"));
    assert!(run()?.is_empty());
    for p in [
        CONFIG,
        "OC/ACPI/Custom.aml",
        "OC/Kexts/Custom.kext/Contents/Info.plist",
    ] {
        assert_eq!(fs::read(efi.join(p))?, b"custom")
    }
    fs::write(efi.join("OC/vault.sig"), "signed")?;
    assert!(run().is_err());
    Ok(())
}
