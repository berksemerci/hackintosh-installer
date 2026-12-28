# Hackintosh Installer

Windows ve Linux x86_64 için Rust ile yazılmış OpenCore hazırlık asistanı. Deneysel 0.3 sürümü donanımı tarar, aday paketleri listeler ve ayrı bir klasörde EFI taslağı oluşturur.

**Bu taslağı doğrudan önyükleme için kullanmayın.** Proje macOS görüntüsü indirmez, USB biçimlendirmez, sistem EFI bölümünü bağlamaz ve otomatik config.plist üretmez. Sürüm denetimi belirli Intel işlemcileri, Intel I225-V ve bazı AMD ekran kartlarını kapsar. Tüm sistemin uyumluluğunu doğrulamaz.

## Kullanım

Güncel kararlı Rust ve Cargo gerekir. Windows'ta Windows PowerShell ve CIM, Linux'ta procfs ve sysfs kullanılır. İndirme için PATH üzerinde curl gerekir. Normal kullanıcı hesabıyla çalıştırın.

~~~sh
cargo build --release --locked
cargo run --release --locked -- scan
cargo run --release --locked -- prepare EFI-draft --macos 12.1
cargo run --release --locked -- analyze EFI-draft/draft/report.json --macos 13.0
~~~

Derlenmiş uygulamayı Windows'ta `target\release\hackintosh-installer.exe`, Linux'ta `./target/release/hackintosh-installer` yolundan aynı alt komutlarla çalıştırabilirsiniz.

- **scan** yerel CPU, anakart, disk modelleri, PCI kimlikleri ve sınıflarını, aday paketleri ve uyarıları JSON olarak gösterir. Donanım raporunu internete göndermez.
- **prepare** taramayı tekrarlar. Hedef klasör yeni olmalıdır. Seçili paketleri GitHub üzerinden indirir, gömülü [katalogdaki](catalog.json) SHA-256 değerlerini denetler ve gerekli dosyaları çıkarır. İndirme istekleri seçilen paketleri GitHub'a gösterir. Hata halinde incomplete dizini kalabilir. Tekrar denemek için yeni bir klasör seçin.

Başarılı işlemde EFI-draft/draft altında report.json, Sample.plist ve EFI dizini bulunur. Rapor donanım modellerini içerir. Paylaşmadan önce inceleyin.

## macOS sürüm denetimi

Üç komutun sonunda da isteğe bağlı `--macos 12.1` veya `--macos 10.15.1` kullanılabilir. `analyze` kaydedilen raporun donanımını çevrimdışı değerlendirir. Sürüm belirtilmezse rapordaki hedefi korur. Hedef yoksa sürüm filtresi uygulanmaz.

[AMD kartlar için Dortania rehberine](https://dortania.github.io/GPU-Buyers-Guide/modern-gpus/amd-gpu.html) göre ilk destek sürümleri aşağıdadır.

| AMD PCI aygıtı (1002) | En düşük macOS |
| --- | --- |
| 731f, 7340, 7341, 7312 | 10.15.1 |
| 73bf, 73a3 | 11.4 |
| 73ff, 73e3 | 12.1 |

`graphics` alanında her kart ayrı değerlendirilir. `below_minimum` görülen kart WhateverGreen seçimini tetiklemez. Başka bir kart bu paketi gerektirebilir. `candidate` yalnızca ön eşleşmedir. `review` ve `unknown` elle kontrol gerektirir. `unsupported` bilinen hızlandırma engelini belirtir.

## Donanım uyumluluğu

`scan`, `analyze` ve `prepare` raporlarında `compatibility` nesnesi bulunur. Eski raporlarda eksik disk listesi `null` kalır. Yeni donanım bilgisini almak için tekrar tarayın. Raporlar disk seri numarasını veya MAC adresini ayrıca toplamaz.

| Alan | Kapsam ve sınırlar |
| --- | --- |
| cpu | Intel Core i3/i5/i7/i9 model adından nesil tahmini. Sandy/Ivy Bridge üst sınırı ve belirli Comet Lake S/H alt sınırı kontrol edilir. Ryzen ve Threadripper için AMD yamaları hatırlatılır. |
| motherboard | Anakart adından yonga seti tahmini. B550 ve A520 için SSDT-CPUR, bazı Intel 300 serisi kartlarda SSDT-PMC kontrolü önerilir. ACPI otomatik değiştirilmez. |
| ethernet | Realtek ve Intel PCI eşleşmeleri. I225-V ile I226-V için elle inceleme gerekir. |
| wifi | Intel ve Broadcom kartlar. PCI sınıfı 0280 başka ağ denetleyicileri de içerebilir. Eşleşmeyen kartlara sürücü atanmaz. |
| storage | RAID, SATA ve NVM denetleyicileri ile disk modelleri ayrı listelenir. PM981, PM991, Micron 2200S, PC711, Intel 600p ve Optane için risk uyarısı, 970 EVO Plus için firmware kontrolü vardır. |

`candidate` olası eşleşme, `review` elle doğrulama, `unknown` yetersiz bilgi, `risk` bilinen sorun ihtimali, `patch_required` yama gereksinimi anlamına gelir. `below_minimum` ve `above_maximum` hedef sürümün ilgili kuralın dışında kaldığını gösterir. Uyarılar taslak oluşturmayı engellemez. Diskler kurulum hedefi olarak seçilmez. Linux sysfs ve Windows CIM bazı OEM disklerde yalnızca parça numarası verebilir.

Ağ kuralları [network.json](network.json) içindedir. Yeni kayıtlar için PCI sınıfını ve üretici ile aygıt kimliğini doğrulayın. [Katalog](catalog.json) IntelMausi 1.0.8 ve itlwm 2.3.0 için upstream arşivlerinden yerelde hesaplanan SHA-256 değerlerini içerir. Bu iki özet ilk indirmenin bağımsız imza doğrulamasını sağlamaz.

### Kural kaynakları

- [Dortania donanım sınırları](https://dortania.github.io/OpenCore-Install-Guide/macos-limits.html), [AMD Vanilla](https://github.com/AMD-OSX/AMD_Vanilla) ve [ACPI tabloları](https://dortania.github.io/OpenCore-Install-Guide/installer-guide/gathering-files.html)
- [Depolama riskleri](https://dortania.github.io/Anti-Hackintosh-Buyers-Guide/Storage.html) ve [anakartlar](https://dortania.github.io/Anti-Hackintosh-Buyers-Guide/Motherboard.html)
- [PCI ID deposu](https://pci-ids.ucw.cz/), [IntelMausi](https://github.com/acidanthera/IntelMausi/releases/tag/1.0.8), [itlwm desteği](https://openintelwireless.github.io/itlwm/Compat.html) ve [kurulum notları](https://openintelwireless.github.io/itlwm/Installation.html)

## Seçim kuralları

| Koşul | Adaylar |
| --- | --- |
| Temel x64 taslağı | OpenCore, OpenRuntime, OpenHfsPlus, Lilu, VirtualSMC |
| Ethernet 10ec:8125 | LucyRTL8125Ethernet |
| Ethernet 10ec:8168 | RealtekRTL8111 |
| Eşleşen 82579, I217, I218, I219 | IntelMausi |
| Eşleşen Intel 8260, 8265/8275, 9x6x, AX200, AX210 | itlwm. HeliPort ayrıca kurulmalı. AirportItlwm ile birlikte kullanmayın. |
| Yukarıdaki GPU adayları, 1002:67df veya 8086:3e92 | WhateverGreen |

PCI kimliği tek başına uyumluluğu garanti etmez. AppleALC katalogda yer alır ancak ses codec bilgisi eksik olduğundan otomatik seçilmez. Bluetooth, disk firmware sürümü, dizüstü ekran bağlantısı ve diğer kartlar için elle inceleme gerekir.

[Donanım sınırlarını](https://dortania.github.io/OpenCore-Install-Guide/macos-limits.html) ve [kext seçimini](https://dortania.github.io/OpenCore-Install-Guide/ktext.html) kontrol edin. İşlemci platformuna göre ACPI tabloları, USB haritası, SMBIOS ve config.plist hazırlayın. Yapılandırmayı aynı [OpenCore](https://github.com/acidanthera/OpenCorePkg) sürümünün ocvalidate aracıyla denetleyin.

## Katkı

~~~sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
~~~

Yeni PCI kurallarına kaynak bağlantısı ve eşleşmeyen bir cihazı da kapsayan test ekleyin. Gerçek seri numarası, ağ adresi veya kişisel rapor göndermeyin. Arşiv testi isteğe bağlıdır. Katalogdaki her dosyayı target altında paket adıyla (örneğin target/OpenCore.zip) sakladıktan sonra `cargo test --locked -- --include-ignored` çalıştırın.

## Lisans

Asistan [GNU GPL v3.0 only](LICENSE) ile lisanslanmıştır. Harici paketler kendi lisanslarına tabidir ve kaynak depoya dahil edilmez.
