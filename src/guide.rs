// SPDX-License-Identifier: GPL-3.0-only
use crate::{Value, advisor::items};
fn text(v: &Value) -> &str {
    v.as_str().unwrap_or("Belirlenemedi")
}
pub const USB: &str = if cfg!(windows) {
    "https://dortania.github.io/OpenCore-Install-Guide/installer-guide/winblows-install.html"
} else {
    "https://dortania.github.io/OpenCore-Install-Guide/installer-guide/linux-install.html"
};
pub const STEPS: [(&str, &str, &str); 7] = [
    (
        "Donanımı doğrulayın",
        "Uyumluluk sayfasındaki engelleri çözün. Desteklenen ekran kartına bağlı bir görüntü çıkışı ve kurtarma için çalışan ağ bağlantısı gerekir. Kırmızı uyarı varsa burada durun.",
        "https://dortania.github.io/OpenCore-Install-Guide/macos-limits.html",
    ),
    (
        "Verileri ve mevcut EFI’yi yedekleyin",
        "Kişisel dosyaları, mevcut EFI bölümünü ve varsa disk şifreleme kurtarma anahtarını ayrı bir ortama yedekleyin. Yedeği açabildiğinizi doğrulayın. Hedef diski model ve kapasiteyle tanımlayın.",
        "https://dortania.github.io/OpenCore-Install-Guide/",
    ),
    (
        "EFI taslağını tamamlayın",
        "EFI hazırlığı sayfasında hedef klasörü seçin. draft/report.json içindeki önerileri okuyun. ACPI yollarını, SMBIOS kimliklerini, USB haritasını ve işlemci yamalarını doğrulayın. Değişikliklerden sonra validate komutunu tekrar çalıştırın. ocvalidate başarısı tek başına yeterli değildir.",
        "https://dortania.github.io/OpenCore-Install-Guide/config.plist/",
    ),
    (
        "Kurtarma USB’sini hazırlayın",
        "Recovery / USB sayfasında taslağı seçip Python 3.8+ ile Recovery indirin. Verilerinizi yedekleyin. Mevcut FAT32 bölümüne kopyalayabilir veya otomatik bölümlemeyi seçebilirsiniz. İkinci seçenek tüm USB diskini siler. Windows için yönetici yetkisi gerekir. Linux için bölümleri ayırın. Model ve seri numarasını kontrol edip silme kodunu girin. Doğrulama bitene kadar belleği çıkarmayın.",
        USB,
    ),
    (
        "Dosya düzenini kontrol edin",
        "USB kökünde EFI ve com.apple.recovery.boot klasörleri yan yana olmalı. Tamamladığınız EFI klasöründe BOOT/BOOTx64.efi ve OC/config.plist bulunmalı. Kurtarma klasöründe eşleşen .dmg ve .chunklist dosyalarını doğrulayın. draft klasörünün tamamını kopyalamayın.",
        USB,
    ),
    (
        "USB üzerinden başlatın",
        "Tek seferlik UEFI önyükleme menüsünden USB’yi seçin. OpenCore menüsünde kurtarma girdisi gizliyse boşluk tuşuna basın. Kurtarmada ağı doğrulayın. Yalnızca önceden belirlediğiniz boş hedefe kurun. Hedef belirsizse Disk İzlencesi’nde hiçbir diski silmeyin.",
        "https://dortania.github.io/OpenCore-Install-Guide/installation/installation-process.html",
    ),
    (
        "İlk açılışı sınayın",
        "Kurulum sırasında yeniden başlatmalarda USB üzerinden OpenCore’a dönün. Ara aşamalarda macOS Installer, tamamlanınca kurulu sistem girdisini seçin. USB’yi saklayın. Grafik hızlandırma, ses, ağ, USB ve uyku işlevlerini test etmeden dahili EFI’yi değiştirmeyin.",
        "https://dortania.github.io/OpenCore-Post-Install/",
    ),
];
pub fn document(plan: &Value, done: &[bool; 7]) -> String {
    let mut s = format!(
        "Hackintosh Installer • Kurulum rehberi\nHedef macOS: {}\n{}\n\n",
        text(&plan["target_macos"]),
        text(&plan["advice"]["reason"])
    );
    for f in items(&plan["advice"]["findings"]) {
        s.push_str(&format!(
            "{} — {}\n{}\n\n",
            text(&f["part"]),
            text(&f["reason"]),
            text(&f["action"])
        ));
    }
    for (i, (name, body, url)) in STEPS.iter().enumerate() {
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
