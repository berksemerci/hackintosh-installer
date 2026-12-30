// SPDX-License-Identifier: GPL-3.0-only
use crate::{Path, Result, Value, lang::pick, media, package};

// Dependency order from OpenCorePkg 1.0.8 Platform/OpenNetworkBoot.
const STACK: &[&str] = &[
    "HiiDatabase.efi",
    "RngDxe.efi",
    "Hash2DxeCrypto.efi",
    "DpcDxe.efi",
    "SnpDxe.efi",
    "MnpDxe.efi",
    "TcpDxe.efi",
    "ArpDxe.efi",
    "Dhcp4Dxe.efi",
    "Ip4Dxe.efi",
    "Udp4Dxe.efi",
    "Dhcp6Dxe.efi",
    "Ip6Dxe.efi",
    "Udp6Dxe.efi",
    "DnsDxe.efi",
    "HttpDxe.efi",
    "HttpUtilitiesDxe.efi",
    "HttpBootDxe.efi",
    "TlsDxe.efi",
];

pub fn stack(plan: &Value) -> Result<&'static [&'static str]> {
    match plan["network_stack"].as_str().unwrap_or("firmware") {
        "firmware" => Ok(&[]),
        "tls" => Ok(&STACK[STACK.len() - 1..]),
        "http" => Ok(&STACK[STACK.len() - 5..]),
        "full" => Ok(STACK),
        _ => Err(pick("Geçersiz ağ profili", "Invalid network stack").into()),
    }
}

pub fn arguments(input: &str) -> Result<String> {
    if input == "dhcp" {
        return Ok("https".into());
    }
    let bad = pick(
        "Sorgu, parola veya boşluk içermeyen bir HTTPS önyükleme adresi girin.",
        "Enter an HTTPS boot URL without a query, credentials or spaces.",
    );
    if input.len() > 1024
        || !input.starts_with("https://")
        || !input.bytes().all(|b| {
            b.is_ascii_graphic() && !matches!(b, b'"' | b'\'' | b'\\' | b'@' | b'#' | b'?')
        })
    {
        return Err(bad.into());
    }
    let url = url::Url::parse(input).map_err(|_| bad)?;
    if url.host().is_none() || url.path() == "/" || url.as_str() != input {
        return Err(bad.into());
    }
    let suffix = if input.ends_with('/') {
        "BaseSystem.dmg"
    } else {
        ""
    };
    Ok(format!("https uri={input}{suffix}"))
}

pub fn check(plan: &Value) -> Result<()> {
    if !plan["target_macos"].is_string()
        || plan["advice"]["status"] != "candidate"
        || !plan["platform"]["smbios"]["model"].is_string()
    {
        return Err(crate::local_format!(
            "Otomatik paket için uygun hedef ve SMBIOS gerekir. {} Önce EFI taslağını inceleyin.",
            "Automatic packaging requires a matching target and SMBIOS. {} Review the EFI draft first.",
            plan["advice"]["reason"].as_str().unwrap_or_default()
        ).into());
    }
    Ok(())
}

pub fn create(
    plan: &Value,
    root: &Path,
    network: Option<&str>,
    progress: impl Fn(&str),
) -> Result<()> {
    check(plan)?;
    let mut plan = plan.clone();
    if let Some(value) = network {
        arguments(value)?;
        stack(&plan)?;
        plan["network_boot"] = value.into();
    }
    package::prepare_with(&plan, root, &progress)?;
    let draft = root.join("draft");
    let dest = draft.join("OpenCore.img");
    media::build(&draft, &dest, false, &progress)?;
    progress(&crate::local_format!(
        "EFI görüntüsü doğrulandı: {} • macOS içermez.",
        "EFI image verified: {} • No macOS included.",
        dest.display()
    ));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn boot_uri_is_data_only() {
        assert_eq!(arguments("dhcp").unwrap(), "https");
        assert_eq!(
            arguments("https://boot.example.org/os/BaseSystem.dmg").unwrap(),
            "https uri=https://boot.example.org/os/BaseSystem.dmg"
        );
        for s in [
            "",
            "http://site/a",
            "https://a/",
            "https://user:pass@a/b",
            "https://site/a?key=x",
            "https://host/a pxe",
            "https://h/a\nipv4",
            "file:///boot",
        ] {
            assert!(arguments(s).is_err())
        }
    }
    #[test]
    fn recovery_is_only_a_boot_argument() {
        assert_eq!(
            arguments("https://boot.example.org/os/").unwrap(),
            "https uri=https://boot.example.org/os/BaseSystem.dmg"
        );
        for ext in ["dmg", "chunklist", "zip"] {
            let entry = serde_json::json!({"url":format!("https://boot.invalid/os/BaseSystem.{ext}"),"sha256":"0"});
            let err = package::download(&entry).unwrap_err();
            assert_eq!(
                err.to_string(),
                pick("Katalog dışı kaynak", "Source outside catalog")
            );
        }
        for (name, n) in [("firmware", 0), ("tls", 1), ("http", 5), ("full", 19)] {
            assert_eq!(
                stack(&serde_json::json!({"network_stack":name}))
                    .unwrap()
                    .len(),
                n
            );
        }
        assert!(stack(&serde_json::json!({"network_stack":"unknown"})).is_err());
    }
    #[test]
    fn no_unattended_bundle_on_blocked_hardware() {
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("draft");
        assert!(
            create(
                &serde_json::json!({"advice":{"status":"blocked"}}),
                &out,
                None,
                |_| {}
            )
            .is_err()
        );
        assert!(!out.exists());
    }
}
