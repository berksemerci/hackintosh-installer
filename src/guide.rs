// SPDX-License-Identifier: GPL-3.0-only
use crate::{Value, advisor::items};
fn text(v: &Value) -> &str {
    v.as_str()
        .unwrap_or(crate::lang::pick("Belirlenemedi", "Not detected"))
}
pub const USB: &str = if cfg!(windows) {
    "https://dortania.github.io/OpenCore-Install-Guide/installer-guide/winblows-install.html"
} else {
    "https://dortania.github.io/OpenCore-Install-Guide/installer-guide/linux-install.html"
};
pub fn steps() -> [(&'static str, &'static str, &'static str); 7] {
    [
        (
            crate::lang::pick("Donanımı doğrulayın", "Verify your hardware"),
            crate::lang::pick(
                "Uyumluluk sayfasındaki engelleri çözün. Desteklenen ekran kartına bağlı bir görüntü çıkışı ve ağdan önyükleme için uyumlu UEFI gerekir. Kırmızı uyarı varsa burada durun.",
                "Resolve the blockers on the Compatibility page. You need a display connected to a supported GPU and compatible UEFI firmware for network boot. Stop if any red warnings remain.",
            ),
            "https://dortania.github.io/OpenCore-Install-Guide/macos-limits.html",
        ),
        (
            crate::lang::pick(
                "Verileri ve mevcut EFI’yi yedekleyin",
                "Back up your files and current EFI",
            ),
            crate::lang::pick(
                "Kişisel dosyaları, mevcut EFI bölümünü ve varsa disk şifreleme kurtarma anahtarını ayrı bir ortama yedekleyin. Yedeği açabildiğinizi doğrulayın. Hedef diski model ve kapasiteyle tanımlayın.",
                "Back up personal data, the active EFI partition and any disk encryption recovery keys to separate storage. Verify the backup opens. Identify the destination by model and capacity.",
            ),
            "https://dortania.github.io/OpenCore-Install-Guide/",
        ),
        (
            crate::lang::pick("EFI taslağını tamamlayın", "Complete your EFI draft"),
            crate::lang::pick(
                "EFI hazırlığı sayfasında hedef klasörü seçin. draft/report.json içindeki önerileri okuyun. ACPI yollarını, SMBIOS kimliklerini, USB haritasını ve işlemci yamalarını doğrulayın. Değişikliklerden sonra validate komutunu tekrar çalıştırın. ocvalidate başarısı tek başına yeterli değildir.",
                "Select an output folder in EFI setup and review draft/report.json. Check ACPI paths, SMBIOS identifiers, USB mapping and CPU patches. Run validate after edits. Passing ocvalidate alone does not guarantee a successful boot.",
            ),
            "https://dortania.github.io/OpenCore-Install-Guide/config.plist/",
        ),
        (
            crate::lang::pick("OpenCore USB hazırlayın", "Prepare the OpenCore USB"),
            crate::lang::pick(
                "Önyükleme USB sayfasında taslağı seçin. Yedek alın. Mevcut FAT32 bölümüne kopyalayın veya tüm USB diskini silen otomatik bölümlemeyi seçin. Modeli ve seri numarasını doğrulayın. Yazma bitene kadar belleği çıkarmayın.",
                "Select the draft under Boot USB. Back up your files. Copy to an existing FAT32 partition or use automatic partitioning, which erases the entire USB drive. Check the model and serial number before confirming. Wait for verification.",
            ),
            USB,
        ),
        (
            crate::lang::pick("Dosya düzenini kontrol edin", "Check the directory layout"),
            crate::lang::pick(
                "USB kökünde EFI/BOOT/BOOTx64.efi, EFI/OC/OpenCore.efi ve EFI/OC/config.plist dosyalarını kontrol edin. Bu paket macOS içermez. Ağdan başlatacaksanız OpenNetworkBoot sürücüsünü, HTTPS adresini veya DHCP ayarlarını doğrulayın.",
                "Check EFI/BOOT/BOOTx64.efi, EFI/OC/OpenCore.efi and EFI/OC/config.plist on the USB. This package contains no macOS files. For network boot, check OpenNetworkBoot and your HTTPS boot URL or DHCP settings.",
            ),
            USB,
        ),
        (
            crate::lang::pick("USB üzerinden başlatın", "Boot from USB"),
            crate::lang::pick(
                "UEFI açılış menüsünden USB seçin. OpenCore içinde ayrı yükleyiciyi veya yapılandırdığınız ağ girdisini açın. Ağdan başlatma için uyumlu UEFI ve güvenilen bir sunucu gerekir. Kurulum hedefi belirsizse işlem yapmayın.",
                "Choose the USB from the UEFI boot menu. In OpenCore choose separate installation media or your configured network entry. Network boot needs compatible firmware and a trusted server. Stop if you are unsure which disk to use.",
            ),
            "https://dortania.github.io/OpenCore-Install-Guide/installation/installation-process.html",
        ),
        (
            crate::lang::pick("İlk açılışı sınayın", "Test the first boot"),
            crate::lang::pick(
                "Kurulum sırasında yeniden başlatmalarda USB üzerinden OpenCore’a dönün. Ara aşamalarda macOS Installer, tamamlanınca kurulu sistem girdisini seçin. USB’yi saklayın. Grafik hızlandırma, ses, ağ, USB ve uyku işlevlerini test etmeden dahili EFI’yi değiştirmeyin.",
                "Return to OpenCore on the USB after each reboot. Choose macOS Installer during installation and the installed system when complete. Keep the USB. Test graphics acceleration, audio, networking, USB and sleep before changing the internal EFI.",
            ),
            "https://dortania.github.io/OpenCore-Post-Install/",
        ),
    ]
}
pub fn document(plan: &Value, done: &[bool; 7]) -> String {
    let mut s = crate::local_format!(
        "Hackintosh Installer • Kurulum rehberi\nHedef macOS: {}\n{}\n\n",
        "Hackintosh Installer • Installation guide\nTarget macOS: {}\n{}\n\n",
        text(&plan["target_macos"]),
        text(&plan["advice"]["reason"])
    );
    if let Some(address) = plan["network_boot"].as_str() {
        let profile = plan["network_stack"].as_str().unwrap_or("firmware");
        let source = if address == "dhcp" {
            "DHCP"
        } else {
            "HTTPS URI"
        };
        s.push_str(&crate::local_format!(
            "OpenNetworkBoot • {source} • {profile}\nEthernet kablosunu bağlayın ve UEFI ağ kartını etkinleştirin. OpenCore menüsünde HTTPS girdisini seçin. DHCP modunda sunucu HTTPS önyükleme adresini sağlamalı. Girdi yoksa UEFI ağ sürücülerini, TLS hatasında sertifika güvenini kontrol edin. Recovery için aynı dizinde imzalı .chunklist ve eşleşen .dmg gerekir. Recovery açılınca internet bağlantısını doğrulayın ve macOS yüklemeyi seçin.\n\n",
            "OpenNetworkBoot • {source} • {profile}\nConnect Ethernet and enable the UEFI NIC. Select the HTTPS entry in OpenCore. In DHCP mode the server must advertise an HTTPS boot URL. Check UEFI network drivers for missing entries and certificate trust for TLS errors. Recovery requires a signed .chunklist and matching .dmg in the same directory. Once in Recovery, check internet access and select Install macOS.\n\n"
        ));
    }
    for f in items(&plan["advice"]["findings"]) {
        s.push_str(&format!(
            "{} — {}\n{}\n\n",
            text(&f["part"]),
            text(&f["reason"]),
            text(&f["action"])
        ));
    }
    for (i, (name, body, url)) in steps().iter().enumerate() {
        s.push_str(&format!(
            "[{}] {}. {}\n{}\n{}\n\n",
            if done[i] { "x" } else { " " },
            i + 1,
            name,
            body,
            url
        ));
    }
    s
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn guide_keeps_warnings_without_identity() {
        let p = serde_json::json!({"target_macos":"15.0","serial":"private","advice":{"findings":[{"part":"GPU","action":"Kontrol et"}]}});
        let s = document(&p, &[false; 7]);
        assert!(s.contains("Kontrol et") && s.contains("15.0") && !s.contains("private"));
        assert_eq!(s.matches("[ ]").count(), 7);
    }
}
