# Hackintosh Installer

Windows ve Linux x86_64 için Rust ile yazılmış OpenCore hazırlık asistanı. Deneysel 0.2 sürümü donanımı tarar, aday paketleri listeler ve ayrı bir klasörde EFI taslağı oluşturur.

**Bu taslağı doğrudan önyükleme için kullanmayın.** Proje macOS görüntüsü indirmez, USB biçimlendirmez, sistem EFI bölümünü bağlamaz ve otomatik config.plist üretmez. Sürüm denetimi belirli AMD ekran kartlarının alt sınırıyla sınırlıdır. Tüm sistemin uyumluluğunu doğrulamaz.

## Kullanım

Güncel kararlı Rust ve Cargo gerekir. Windows'ta Windows PowerShell ve CIM, Linux'ta procfs ve sysfs kullanılır. İndirme için PATH üzerinde curl gerekir. Normal kullanıcı hesabıyla çalıştırın.

~~~sh
cargo build --release --locked
cargo run --release --locked -- scan
cargo run --release --locked -- prepare EFI-draft --macos 12.1
cargo run --release --locked -- analyze EFI-draft/draft/report.json --macos 13.0
~~~

Derlenmiş uygulamayı Windows'ta `target\release\hackintosh-installer.exe`, Linux'ta `./target/release/hackintosh-installer` yolundan aynı alt komutlarla çalıştırabilirsiniz.

- **scan** yerel CPU, anakart, PCI kimlikleri ve sınıflarını, aday paketleri ve uyarıları JSON olarak gösterir. Donanım raporunu internete göndermez.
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

## Seçim kuralları

| Koşul | Adaylar |
| --- | --- |
| Temel x64 taslağı | OpenCore, OpenRuntime, OpenHfsPlus, Lilu, VirtualSMC |
| Ethernet 10ec:8125 | LucyRTL8125Ethernet |
| Ethernet 10ec:8168 | RealtekRTL8111 |
| Yukarıdaki GPU adayları, 1002:67df veya 8086:3e92 | WhateverGreen |

PCI kimliği tek başına uyumluluğu garanti etmez. AppleALC katalogda yer alır ancak ses codec bilgisi eksik olduğundan otomatik seçilmez. Wi-Fi, Bluetooth, disk modeli, dizüstü ekran bağlantısı ve diğer kartlar için elle inceleme gerekir.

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
