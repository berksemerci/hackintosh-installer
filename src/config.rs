// SPDX-License-Identifier: GPL-3.0-only
use crate::{Path, Result, Value as Json, fs};
use plist::{Dictionary, Value};

const APPLE: &str = "7C436110-AB2A-4BBB-A880-FE41995C9F82";
const ORDER: [&str; 8] = [
    "Lilu",
    "VirtualSMC",
    "WhateverGreen",
    "AppleALC",
    "IntelMausi",
    "RealtekRTL8111",
    "LucyRTL8125Ethernet",
    "itlwm",
];

fn section<'a>(v: &'a mut Value, path: &str) -> Result<&'a mut Value> {
    let mut item = v;
    for key in path.split('/') {
        item = item
            .as_dictionary_mut()
            .and_then(|d| d.get_mut(key))
            .ok_or_else(|| {
                crate::local_format!(
                    "Sample.plist içinde eksik alan: {path}",
                    "Missing Sample.plist field: {path}"
                )
            })?;
    }
    Ok(item)
}

fn record(fields: &[(&str, &str)]) -> Value {
    let mut d = Dictionary::new();
    for &(k, v) in fields {
        d.insert(k.into(), v.into());
    }
    d.insert("Enabled".into(), true.into());
    Value::Dictionary(d)
}

fn kext(name: &str) -> Value {
    record(&[
        ("Arch", "Any"),
        ("BundlePath", &format!("{name}.kext")),
        ("Comment", name),
        ("ExecutablePath", &format!("Contents/MacOS/{name}")),
        ("MinKernel", ""),
        ("MaxKernel", ""),
        ("PlistPath", "Contents/Info.plist"),
    ])
}

fn driver(file: &str) -> Value {
    let mut v = record(&[("Arguments", ""), ("Comment", ""), ("Path", file)]);
    let d = v.as_dictionary_mut().unwrap();
    d.insert("HideVerbose".into(), false.into());
    d.insert("LoadEarly".into(), false.into());
    v
}

fn boot_args(plan: &Json) -> String {
    let mut args = String::from("-v keepsyms=1");
    if plan["packages"]["WhateverGreen"].is_object()
        && plan["graphics"].as_array().is_some_and(|gpus| {
            gpus.iter().any(|g| {
                g["status"] == "candidate"
                    && g["id"]
                        .as_str()
                        .and_then(crate::graphics::navi_minimum)
                        .is_some()
            })
        })
    {
        args.push_str(" agdpmod=pikera");
    }
    args
}

fn selected(plan: &Json) -> Result<Vec<&'static str>> {
    let packages = plan["packages"].as_object().ok_or(crate::lang::pick(
        "Eksik paket listesi",
        "Missing package list",
    ))?;
    for key in packages.keys() {
        if key != "OpenCore" && !ORDER.contains(&key.as_str()) {
            return Err(crate::local_format!(
                "Kext sırası tanımsız: {key}",
                "Undefined kext order: {key}"
            )
            .into());
        }
    }
    for required in ["OpenCore", "Lilu", "VirtualSMC"] {
        if !plan["packages"][required].is_object() {
            return Err(crate::local_format!(
                "Eksik paket: {required}",
                "Missing package: {required}"
            )
            .into());
        }
    }
    Ok(ORDER
        .into_iter()
        .filter(|k| packages.contains_key(*k))
        .collect())
}

pub fn generate(plan: &Json, root: &Path, archive: &[u8]) -> Result<()> {
    let oc = root.join("EFI/OC");
    let mut config = Value::from_file(root.join("Sample.plist"))?;
    config
        .as_dictionary_mut()
        .ok_or(crate::lang::pick(
            "Sample.plist sözlük değil",
            "Sample.plist is not a dictionary",
        ))?
        .retain(|k, _| !k.starts_with('#'));
    for path in [
        "ACPI/Add",
        "ACPI/Delete",
        "ACPI/Patch",
        "Booter/MmioWhitelist",
        "Booter/Patch",
        "Kernel/Block",
        "Kernel/Force",
        "Kernel/Patch",
        "Misc/Entries",
        "Misc/Tools",
        "UEFI/ReservedMemory",
        "UEFI/Unload",
    ] {
        *section(&mut config, path)? = Value::Array(vec![]);
    }
    for path in [
        "DeviceProperties/Add",
        "DeviceProperties/Delete",
        "NVRAM/Delete",
    ] {
        *section(&mut config, path)? = Value::Dictionary(Dictionary::new());
    }
    let mut add = vec![];
    for name in selected(plan)? {
        let bundle = oc.join(format!("Kexts/{name}.kext/Contents"));
        let info = Value::from_file(bundle.join("Info.plist"))?;
        if info
            .as_dictionary()
            .and_then(|d| d.get("CFBundleExecutable"))
            .and_then(Value::as_string)
            != Some(name)
            || !bundle.join("MacOS").join(name).is_file()
        {
            return Err(crate::local_format!(
                "Eksik veya tutarsız kext: {name}",
                "Missing or inconsistent kext: {name}"
            )
            .into());
        }
        add.push(kext(name));
    }
    *section(&mut config, "Kernel/Add")? = Value::Array(add);
    let mut drivers = vec!["OpenRuntime.efi", "OpenHfsPlus.efi"];
    let network = plan["network_boot"]
        .as_str()
        .map(crate::bundle::arguments)
        .transpose()?;
    if network.is_some() {
        let stack = crate::bundle::stack(plan)?;
        if !stack.is_empty() {
            let mut zip = zip::ZipArchive::new(std::io::Cursor::new(archive))?;
            for &file in stack {
                let mut driver = zip.by_name(&format!("X64/EFI/OC/Drivers/{file}"))?;
                let mut output = fs::File::create_new(oc.join("Drivers").join(file))?;
                std::io::copy(&mut driver, &mut output)?;
                drivers.push(file);
            }
        }
        *section(&mut config, "Misc/Security/DmgLoading")? = "Signed".into();
        *section(&mut config, "UEFI/ConnectDrivers")? = true.into();
        drivers.push("OpenNetworkBoot.efi");
    }
    for file in &drivers {
        if !oc.join("Drivers").join(file).is_file() {
            return Err(crate::local_format!(
                "Eksik UEFI sürücüsü: {file}",
                "Missing UEFI driver: {file}"
            )
            .into());
        }
    }
    *section(&mut config, "UEFI/Drivers")? = Value::Array(
        drivers
            .into_iter()
            .map(|file| {
                let mut row = driver(file);
                if file == "OpenNetworkBoot.efi"
                    && let Some(args) = &network
                {
                    row.as_dictionary_mut()
                        .unwrap()
                        .insert("Arguments".into(), args.clone().into());
                }
                row
            })
            .collect(),
    );
    // Preserve the sample's device and filesystem restrictions, adding USB, HFS and ESP.
    let policy = section(&mut config, "Misc/Security/ScanPolicy")?;
    let flags = policy.as_unsigned_integer().ok_or("ScanPolicy")?;
    *policy = Value::Integer((flags | 0x0020_0600).into());
    *section(&mut config, "Misc/Boot/ShowPicker")? = true.into();
    *section(&mut config, "Misc/Boot/HideAuxiliary")? = false.into();
    if let Some(quirks) = plan["platform"]["booter_quirks"].as_object() {
        for (key, value) in quirks {
            *section(&mut config, &format!("Booter/Quirks/{key}"))? =
                value.as_bool().ok_or("Booter/Quirks")?.into();
        }
    }
    let amd = plan["compatibility"]["cpu"]["status"] == "patch_required";
    *section(&mut config, "Kernel/Emulate/DummyPowerManagement")? = amd.into();
    *section(&mut config, "Kernel/Quirks/DisableLinkeditJettison")? = true.into();
    *section(&mut config, "Misc/Security/Vault")? = "Optional".into();
    *section(&mut config, "NVRAM/Add")? = Value::Dictionary(Dictionary::from_iter([(
        APPLE.to_string(),
        Value::Dictionary(Dictionary::from_iter([(
            "boot-args".to_string(),
            Value::String(boot_args(plan)),
        )])),
    )]));

    let mut tables = Vec::new();
    for table in plan["platform"]["acpi"]
        .as_array()
        .ok_or(crate::lang::pick("ACPI planı", "ACPI plan"))?
    {
        let file = table["file"]
            .as_str()
            .ok_or(crate::lang::pick("ACPI dosyası", "ACPI file"))?;
        let enabled = table["enabled"]
            .as_bool()
            .ok_or(crate::lang::pick("ACPI durumu", "ACPI status"))?;
        let mut row = record(&[("Path", file), ("Comment", file.trim_end_matches(".aml"))]);
        row.as_dictionary_mut()
            .unwrap()
            .insert("Enabled".into(), enabled.into());
        tables.push(row);
    }
    *section(&mut config, "ACPI/Add")? = Value::Array(tables);
    let model = plan["platform"]["smbios"]["model"].as_str();
    let generic = section(&mut config, "PlatformInfo/Generic")?
        .as_dictionary_mut()
        .ok_or("Generic")?;
    for key in [
        "MLB",
        "SystemSerialNumber",
        "SystemUUID",
        "SystemProductName",
    ] {
        generic.insert(key.into(), "".into());
    }
    generic.insert("ROM".into(), Value::Data(vec![0; 6]));
    if let Some(model) = model {
        crate::platform::identity(generic, model, archive)?;
    } else {
        for key in ["Automatic", "UpdateDataHub", "UpdateNVRAM", "UpdateSMBIOS"] {
            *section(&mut config, &format!("PlatformInfo/{key}"))? = false.into();
        }
    }
    config.to_writer_xml(fs::File::create_new(oc.join("config.plist"))?)?;
    Ok(())
}

pub fn utility(archive: &[u8], program: &str) -> Result<(tempfile::TempDir, std::path::PathBuf)> {
    let catalog: Json = serde_json::from_str(include_str!("../catalog.json"))?;
    crate::package::verify(
        archive,
        catalog["OpenCore"]["sha256"]
            .as_str()
            .ok_or("OpenCore SHA-256")?,
    )?;
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(archive))?;
    let name = format!(
        "{}.{}",
        program,
        if cfg!(windows) { "exe" } else { "linux" }
    );
    let dir = tempfile::tempdir()?;
    let tool = dir.path().join(&name);
    {
        let mut exe = fs::File::create_new(&tool)?;
        std::io::copy(
            &mut zip.by_name(&format!("Utilities/{program}/{name}"))?,
            &mut exe,
        )?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            exe.set_permissions(fs::Permissions::from_mode(0o700))?;
        }
    }
    Ok((dir, tool))
}

pub fn validate(archive: &[u8], config: &Path, log: Option<&Path>) -> Result<String> {
    let (dir, tool) = utility(archive, "ocvalidate")?;
    // Use a fixed filename so paths with non-ASCII characters work on Windows.
    fs::copy(config, dir.path().join("config.plist"))?;
    let output = crate::command(tool)
        .current_dir(dir.path())
        .arg("config.plist")
        .output()?;
    let message = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    if let Some(file) = log {
        fs::write(file, &message)?;
    }
    if !output.status.success() {
        return Err(format!("ocvalidate ({}): {message}", output.status).into());
    }
    Ok(message)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{evaluate, graphics::Version};
    use serde_json::json;

    #[test]
    fn lilu_precedes_plugins_and_network() {
        let p=evaluate(&json!({"pci":[{"class":"0280","id":"8086:2725"},{"class":"0200","id":"8086:153a"},{"class":"0300","id":"1002:73ff"}]}),None).unwrap();
        assert_eq!(
            selected(&p).unwrap(),
            ["Lilu", "VirtualSMC", "WhateverGreen", "IntelMausi", "itlwm"]
        );
        assert!(boot_args(&p).contains("agdpmod=pikera"));
    }

    #[test]
    fn rejected_gpu_never_sets_pikera() {
        let hw =
            json!({"pci":[{"class":"0300","id":"1002:73ff"},{"class":"0302","id":"8086:3e92"}]});
        let p = evaluate(&hw, Some(Version::parse("12.0").unwrap())).unwrap();
        assert!(p["packages"]["WhateverGreen"].is_object());
        assert!(!boot_args(&p).contains("pikera"));
    }

    #[test]
    fn missing_or_unordered_packages_are_errors() {
        let mut p = json!({"packages":{"OpenCore":{},"Lilu":{}}});
        assert!(selected(&p).is_err());
        p["packages"]["VirtualSMC"] = json!({});
        p["packages"]["NewKext"] = json!({});
        assert!(selected(&p).is_err());
    }

    #[test]
    fn bad_zip_is_rejected_before_execution() {
        let err = validate(b"not an archive", Path::new("missing"), None).unwrap_err();
        assert!(err.to_string().contains("SHA-256"));
    }
}
