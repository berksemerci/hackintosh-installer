// SPDX-License-Identifier: GPL-3.0-only
use crate::{Path, Result, Value, lang::pick, media, package};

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
    Ok(format!("https uri={input}"))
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
