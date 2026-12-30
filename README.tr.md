# <img src="assets/logo.png" width="52" alt=""> Hackintosh Installer

Windows ve Linux x86_64 için Rust ile yazılmış OpenCore hazırlık asistanı. v1.1.0 masaüstü sihirbazı açılışta donanımı tarar, dokuz macOS hedefini karşılaştırır ve seçiminize göre ayrı bir klasörde EFI taslağı oluşturur.

## v1.1.0 indir

Sisteminize uygun paketi ve aynı satırdaki SHA-256 dosyasını indirin. Kurulumdan önce [İngilizce sürüm notlarındaki](https://github.com/berksemerci/hackintosh-installer/releases/tag/v1.1.0) komutlarla dosyayı doğrulayın. v0.9.0 kullanıyorsanız v1.1.0 sürümünü elle kurun. Uygulama içi güncelleme v1.0.0 ve sonraki sürümlerde bulunur.

| Platform | Paket | İndir | Doğrulama |
| --- | --- | --- |
| Windows x86-64 | Kurulum | [EXE](https://github.com/berksemerci/hackintosh-installer/releases/download/v1.1.0/hackintosh-installer-1.1.0-windows-x86_64-setup.exe) | [SHA-256](https://github.com/berksemerci/hackintosh-installer/releases/download/v1.1.0/hackintosh-installer-1.1.0-windows-x86_64-setup.exe.sha256) |
| Windows x86-64 | Taşınabilir | [ZIP](https://github.com/berksemerci/hackintosh-installer/releases/download/v1.1.0/hackintosh-installer-1.1.0-windows-x86_64.zip) | [SHA-256](https://github.com/berksemerci/hackintosh-installer/releases/download/v1.1.0/hackintosh-installer-1.1.0-windows-x86_64.zip.sha256) |
| Debian / Ubuntu x86-64 | Kurulum | [DEB](https://github.com/berksemerci/hackintosh-installer/releases/download/v1.1.0/hackintosh-installer-1.1.0-linux-x86_64.deb) | [SHA-256](https://github.com/berksemerci/hackintosh-installer/releases/download/v1.1.0/hackintosh-installer-1.1.0-linux-x86_64.deb.sha256) |
| Linux x86-64 | Taşınabilir | [TAR.GZ](https://github.com/berksemerci/hackintosh-installer/releases/download/v1.1.0/hackintosh-installer-1.1.0-linux-x86_64.tar.gz) | [SHA-256](https://github.com/berksemerci/hackintosh-installer/releases/download/v1.1.0/hackintosh-installer-1.1.0-linux-x86_64.tar.gz.sha256) |

- **Windows** — EXE kurucusu mevcut kullanıcı için uygulamayı yükler ve Başlat menüsüne kısayol ekler. Taşınabilir sürüm için ZIP arşivini açıp `hackintosh-installer.exe` dosyasını çalıştırın.
- **Debian / Ubuntu** — İndirme klasöründe `sudo apt install ./hackintosh-installer-1.1.0-linux-x86_64.deb` komutunu çalıştırın. Sonraki güncellemeleri paket yöneticisi üzerinden yapın.
- **Taşınabilir Linux** — TAR.GZ arşivini açıp uygulama klasöründe `./hackintosh-installer gui` komutunu çalıştırın.

## v1.0 • Dil ve uygulama güncellemeleri

Türkçe ve İngilizce dil seçenekleri hem kurulum paketlerinde hem taşınabilir sürümlerde bulunur.

- **Ayarlar → Dil / Language** üzerinden Türkçe veya İngilizce seçin. Arayüz, donanım önerileri ve yeni rehberler seçilen dilde gösterilir. Tek komut için `hackintosh-installer --lang en scan` veya `hackintosh-installer --lang tr scan` kullanabilirsiniz.
- Grafik arayüz açılışta GitHub Releases üzerinden kararlı sürümleri denetler. Bu denetimi kapatabilir veya **Şimdi denetle** düğmesini kullanabilirsiniz. Donanım raporu GitHub’a gönderilmez.
- Otomatik kurulum başlangıçta kapalıdır. Açarsanız uygulama boşta kaldığında daha yeni kararlı sürümü indirir. GitHub dosya özetleri ve SHA-256 dosyası doğrulandıktan sonra yalnızca uygulamanın çalıştırılabilir dosyası değiştirilir. Uygulama klasörü yazılabilir olmalıdır. Yeni sürüm bir sonraki açılışta çalışır.
- Tercihler Windows’ta `%APPDATA%\hackintosh-installer\settings.json`, Linux’ta `$XDG_CONFIG_HOME/hackintosh-installer/settings.json` altında tutulur. Linux’ta varsayılan konum `~/.config/hackintosh-installer/settings.json` olur.

![Ayarlar](docs/settings.png)

## v1.1 • Ağdan Recovery

Örnekteki sunucuyu aynı dizinde eşleşen `BaseSystem.dmg` ve imzalı `BaseSystem.chunklist` sunan güvenilir HTTPS sunucunuzla değiştirin. Uygulama, sonu / olan dizin adresine `BaseSystem.dmg` ekler ve sunucuya bağlanmadan adresi EFI’ye yazar. DHCP kullanıyorsanız tam HTTPS dosya adresini ağdan sağlayın.


```sh
hackintosh-installer bundle recovery-usb --boot-url https://boot.example.org/recovery/ --net-stack firmware
hackintosh-installer bundle dhcp-usb --boot-url dhcp --net-stack tls
```

Önce **firmware** seçin. Yalnız TLS eksikse **tls**, mevcut IP yığınına DNS, HTTP Boot ve TLS eklemek için **http**, ağ yığını yoksa **full** kullanın. Tüm profiller HTTPS gerektirir. [UEFI sürücülerini kontrol edin](https://github.com/acidanthera/OpenCorePkg/blob/1.0.8/Platform/OpenNetworkBoot/README.md) ve aynı sürücüleri iki kez yüklemeyin.

Ethernet kablosunu bağlayıp USB’den başlatın ve OpenCore menüsünde HTTPS girdisini seçin. Dosyaları OpenCore yükler ve imzayı doğrular. Recovery içinde internet bağlantısını kontrol edip kurulumu başlatın. macOS kext’leri UEFI ağ kartı sürücüsünün yerini tutmaz.

Rapordaki `platform.booter_quirks` bölümünü inceleyin. Masaüstü Core 8–9. nesil Z390/B360/H310/H370 ve 10. nesil Z490/B460/H470 eşleşmelerinde bellek haritası ayarları otomatik uygulanır. Başlatmadan önce UEFI MAT desteğini kontrol edin.

## v0.9 • Kurulum sonrası EFI bakımı

Windows grafik sürümü doğrudan uygulama penceresiyle açılır. Donanım taraması ve yardımcı araçlar ayrı komut penceresi açmaz. Terminalden verilen komutlar mevcut konsola bağlanır. Yalnızca komut satırı için `cargo build --release --locked --no-default-features` kullanılabilir.

1. macOS’u USB üzerinden başlatıp donanımınızı sınayın. Çalışan USB’yi ve ayrıca EFI yedeğinizi saklayın. Güncelleme ve aktarım doğrulaması için internet gerekir.
2. **EFI bakımı → Bölümleri tara** seçeneğini açın. Windows’ta yönetici yetkisi gerekebilir. Sürücü harfi olmayan FAT32 ESP’ler birim yolu ile gösterilir. Linux’ta USB ve sistem EFI bölümlerini önce bağlayın. Hedefte yazma izni ve yeni kopyaya yetecek alan gerekir.
3. **USB’den sistem EFI’sine aktar** ile çalışan USB ve doğru diskteki GPT EFI sistem bölümünü seçin. Diskleri dikkatle karşılaştırın. Yalnızca `EFI/OC` ve `EFI/BOOT/BOOTx64.efi` değiştirilir. Microsoft ve Linux dizinleri korunur. Varsayılan açılış dosyası değişebilir. UEFI önyükleme sırası değiştirilmez.
4. **OpenCore ve kext güncelle** ile önce USB üzerinde deneyin. OpenCore seçimi, çekirdek ve açılış dosyalarını, OpenRuntime’ı ve pakette karşılığı olan mevcut sürücü ve araçları [katalogdaki](catalog.json) sürüme getirir. Daha yeni OpenCore kuruluysa sürüm düşebilir. Kext’lerde yalnızca daha eski olduğu saptanan destekli paketler değiştirilir. Katalog dışındaki paketler ve sürümü okunamayanlar korunur.

Paketler SHA-256 ile doğrulanır. Güncelleme mevcut config.plist, SMBIOS ve ACPI ayarlarını korur. Otomatik şema dönüşümü yapılmaz. Vault imzalı yapılandırmaların güncellemesi reddedilir. ocvalidate veya etkin dosya denetimi başarısız olursa mevcut dosyalar değiştirilmez.

**Geri dönüş** için çalışan USB’den başlatın. Hedef kökündeki işlem sonucunda belirtilen `HI-backup-*` klasörünü bulun. Mevcut OC ve BOOTx64.efi dosyalarını ayrı bir yerde saklayıp yedekte varsa `OC` klasörünü `EFI/OC` ve `BOOT/BOOTx64.efi` dosyasını `EFI/BOOT/BOOTx64.efi` konumuna geri alın. Değişim sırasında hata oluşursa uygulama önceki dosyaları geri taşımayı dener. Güç kesintisine karşı ayrı yedek gerekir.

Komut satırında `efi-list` çıktısındaki bölüm köklerini kullanın. Güncelleme seçenekleri `core`, `kexts` ve `all` olarak sunulur.

```text
hackintosh-installer efi-list
hackintosh-installer efi-copy <USB-kökü> <ESP-kökü> --confirm
hackintosh-installer efi-update <bölüm-kökü> kexts --confirm
```

## v0.8 • Otomatik USB hazırlama

**Bu seçenek seçilen fiziksel diskteki bütün bölümleri siler.** Geri alma yoktur. Önce yedek alın. Taslağı ve programı başka bir diskte tutun. İşlem güvenli veri imhası sağlamaz.

1. EFI hazırlığını tamamlayın. **Önyükleme USB’si → Otomatik bölümleme ve biçimlendirme** altında fiziksel USB disklerini tarayın. 512 bayt mantıksal sektörlü, seri numarası okunabilen, 1 GiB–2 TiB diskler desteklenir.
2. Modeli, seri numarasını ve kapasiteyi kontrol edin. İlgili diskin silme kodunu yazın, kutuyu işaretleyin ve işlemi başlatın. Güç ve USB bağlantısını kesmeyin.
3. Windows’ta yönetici yetkisi gerekir. Etkin MBR bölümü en fazla 30 GiB olarak oluşturulur ve FAT32 biçimlendirilir. Linux’ta çıkarılabilir USB’nin tüm bölümlerini önce ayırın. lsblk, geçici görüntü alanı ve aygıta okuma/yazma izni gerekir. Asistan MBR ve FAT32 içeren doğrulanmış görüntüyü aygıta yazar. Bölüm kurulum dosyalarının boyutuna göre ayrılır. Her iki platformda da kalan alan ayrılmamış olur.
4. Doğrulama tamamlanınca belleği güvenle çıkarıp yeniden takın. UEFI üzerinden USB’yi seçin. EFI taslağının donanımınıza uygunluğunu ayrıca kontrol edin.

Komut satırında önce `hackintosh-installer disks` ile hedefi belirleyin. Aşağıdaki yer tutucuyu yalnızca silmek istediğiniz USB’nin koduyla değiştirin.

```text
hackintosh-installer format-usb draft --erase SIL-XXXXXXXX
```

### Uygulama simgesi

Windows derlemesi çok boyutlu simgeyi EXE içine gömer. Pencere ve yan menü aynı [logoyu](assets/logo.svg) kullanır. [Favicon](assets/favicon.ico) ayrıca sunulur. Linux masaüstü menüsü için derlemeden sonra aşağıdaki dosyaları kurun. Kullanıcının PATH değişkeninde ~/.local/bin olmalıdır.

```sh
install -Dm755 target/release/hackintosh-installer ~/.local/bin/hackintosh-installer
install -Dm644 assets/logo.png ~/.local/share/icons/hicolor/256x256/apps/hackintosh-installer.png
install -Dm644 assets/hackintosh-installer.desktop ~/.local/share/applications/hackintosh-installer.desktop
```

## v1.0 • OpenCore önyükleme paketi

1. **EFI hazırlığı** ekranında hedef sürümü ve çıktı klasörünü seçin. Donanım eşleştiğinde aynı adımda doğrulanmış `OpenCore.img` oluşturabilirsiniz. Manuel ayarlar gerekiyorsa önce EFI taslağını inceleyin.
2. Uygulama macOS veya DMG indirmez. Çevrimdışı kurulum için ayrı bir yükleyici gerekir. [OpenNetworkBoot](https://dortania.github.io/docs/release/Configuration.html#opennetworkboot) etkinse HTTPS adresi veya DHCP ile verilen ağ girdisi kullanılabilir. Adres EFI içinde saklanır. Gizli bilgi girmeyin. Uyumlu ağ donanımı, UEFI ağ kartı desteği ve güvenilen sunucu sertifikası gerekir. OpenCore kendiliğinden Apple indirme adresi bulmaz.
3. USB sayfasında taslağı seçin. Bağlı FAT32 belleğe yalnızca EFI kopyalanır. Önceden mevcut EFI korunur.
4. ocvalidate, etkin EFI dosyaları ve SHA-256 kontrollerinin tamamlanmasını bekleyin. USB üzerinden başlayıp elinizdeki yükleyiciyi veya ağ girdisini seçin.

Son komutta kendi USB kökünüzü kullanın (Windows örneği `E:\`).

```text
hackintosh-installer bundle Boot-paketi --macos 15.0
hackintosh-installer image draft OpenCore.img
hackintosh-installer drives
hackintosh-installer usb draft /media/user/USB
```

**Bu taslağı doğrudan önyükleme için kullanmayın.** Sistem EFI bölümü bağlanmaz. Otomatik üretilen config.plist için platforma özel ayarlar gerekir. Sürüm denetimi belirli Intel işlemcileri, Intel I225-V ve bazı AMD ekran kartlarını kapsar. Tüm sistemin uyumluluğunu doğrulamaz.

![Örnek Z390 ve RX 6600 profiliyle grafik arayüz](docs/wizard.png)

[Donanım](docs/hardware.png) · [macOS seçimi](docs/versions.png) · [EFI bakımı](docs/maintenance.png)

## Grafik arayüz

Derlenmiş uygulamayı çift tıklayarak veya `hackintosh-installer gui` ile açın. Argümansız çalıştırma da sihirbazı başlatır. Grafik arayüz Rust, egui ve eframe kullanır. Linux için X11 veya Wayland masaüstü ve OpenGL gerekir. Dahili dosya seçicide hızlı erişim konumlarını, klasör aramasını veya tam yol alanını kullanın. Üst dizin düğmesi bir seviye yukarı çıkar. Esc seçimden vazgeçer. Rapor kaydederken .json uzantısı otomatik eklenir, var olan dosyaların üzerine yazılmaz.

1. **Donanım** ekranı işlemci çekirdeklerini, iş parçacıklarını, RAM kapasitesini, anakartı, BIOS sürümünü, grafik ve ağ kartlarını, disk boyutlarını ve firmware bilgisini sistemin sunduğu ölçüde gösterir. PCI aygıtlarını model, sınıf veya kimliğe göre arayabilirsiniz.
2. **Uyumluluk** ekranı [engelleri ve çözüm önerilerini](docs/compatibility.png) listeler. Sürüm satırının üzerine gelerek gerekçesini görün. Hedefi seçebilir veya tam sürüm girebilirsiniz. Seçim değiştiğinde paketler, SSDT ve SMBIOS yeniden değerlendirilir.
3. [EFI planı](docs/efi-plan.png) ekranında paket sürümlerini ve etkin tabloları kontrol edin. Ana klasörü seçip taslak uyarısını onaylayın. Hazırlama sırasında GitHub üzerinden indirme yapılır. Var olan EFI-draft dizini korunur ve gerekirse yeni dizine numara eklenir.
4. **EFI hazırlığı** tamamlanınca doğrulanan taslağın klasörünü açın. Raporu kaydet seçeneği donanım bilgisi içeren JSON dosyasını yeni bir dosyaya yazar.

## Kurulum yardımı

Sol menüdeki [Kurulum rehberi](docs/guide.png) yedi adım içerir. Genel bakıştaki engelleri kontrol ettikten sonra sistem yedeği, EFI denetimi, kurtarma USB’si, klasör yapısı, ilk açılış ve kurulum sonrası testleri sırayla inceleyin. Windows ve Linux için ayrı USB kılavuzu bağlantıları bulunur. Asistan macOS kurulumunu başlatmaz.

Her başarılı taslakta `draft/Kurulum-Rehberi.txt` otomatik oluşur. Güncel işaretleri ve aygıta özel uyarıları saklamak için **Rehberi kaydet** ile boş bir klasör seçin. Aynı adda bir dosya varsa üzerine yazılmaz. Yeniden tarama ve hedef değişikliği işaretleri sıfırlar.

### Sürüm önerisi nasıl çalışır?

`advice.versions` tablosu High Sierra 10.13.6 ile Tahoe 26.0 arasında dokuz referans sürümünü değerlendirir. İşlemci sınırları, uygun grafik adayı, hedefle eşleşen SMBIOS profili ve bilinen depolama riskleri dikkate alınır. En yeni aday veya koşullu hedef seçilir. Koşullu öneriler işlemci yamaları gibi ek işlemler gerektirir. Tahoe, kext ve platform doğrulaması için elle incelemeye bırakılır. Sürümler karşılaştırma noktalarıdır. En son güvenlik güncellemesini belirtmez.

Grafik hızlandırması için bir aday yoksa, SMBIOS seçilemiyorsa, RAID riski varsa veya taranan disklerin tümü riskli görünüyorsa otomatik seçim yapılmaz. Örneğin RTX ve UHD 770 bulunan sistemde sürümü değiştirmek grafik desteği sağlamaz. İnceleme için yine de elle hedef seçilebilir. `advice.recommended` genel öneriyi, `advice.status` mevcut hedefin durumunu ve `advice.findings` gerekçelerle çözüm adımlarını içerir. Tarama tüm modelleri kapsamaz. Sonuçlar gerçek önyükleme testi yerine geçmez.

## Kullanım

Güncel kararlı Rust ve Cargo gerekir. Windows'ta Windows PowerShell ve CIM, Linux'ta procfs ve sysfs kullanılır. İndirme için PATH üzerinde curl gerekir. Normal kullanıcı hesabıyla çalıştırın.

~~~sh
cargo build --release --locked
cargo run --release --locked -- gui
cargo run --release --locked -- scan
cargo run --release --locked -- prepare EFI-draft --macos 12.1
cargo run --release --locked -- analyze EFI-draft/draft/report.json --macos 13.0
cargo run --release --locked -- validate EFI-draft/draft/EFI/OC/config.plist
~~~

Grafik bağımlılıkları olmadan yalnızca CLI derlemek için `cargo build --release --locked --no-default-features` kullanın.

Derlenmiş uygulamayı Windows'ta `target\release\hackintosh-installer.exe`, Linux'ta `./target/release/hackintosh-installer` yolundan aynı alt komutlarla çalıştırabilirsiniz.

- **scan** yerel CPU, kasa türü, anakart, disk modelleri, PCI kimlikleri ve sınıflarını, aday paketleri ve uyarıları JSON olarak gösterir. Donanım raporunu internete göndermez.
- **prepare** taramayı tekrarlar. Hedef klasör yeni olmalıdır. Seçili paketleri GitHub üzerinden indirir, gömülü [katalogdaki](catalog.json) SHA-256 değerlerini denetler ve gerekli dosyaları çıkarır. İndirme istekleri seçilen paketleri GitHub'a gösterir. Hata halinde incomplete dizini kalabilir. Tekrar denemek için yeni bir klasör seçin.

- **validate** mevcut bir config.plist dosyasının geçici kopyasını denetler. Varsayılan olarak katalogdaki OpenCore sürümünü indirir. Çevrimdışı kullanım için ikinci argüman olarak katalogla eşleşen ZIP arşivini verin. Örneğin `hackintosh-installer validate config.plist OpenCore-1.0.8-RELEASE.zip`. Yapılandırma internete gönderilmez.

## ACPI, SSDT ve SMBIOS

`scan` ve `analyze` çıktısında `platform` alanını inceleyin. `chassis` Windows CIM veya Linux DMI kasa koduna dayanır. `acpi` tablosu her dosyanın seçilme nedenini ve etkinlik durumunu gösterir. `smbios` alanında model ve hedef sürüm sınırları bulunur. Kasa bilgisi olmayan eski raporlar için tekrar tarama gerekir.

### SSDT seçimi

| Donanım | Taslağa eklenen tablo |
| --- | --- |
| Intel Core 6–14 masaüstü veya Ryzen masaüstü | SSDT-EC-USBX-DESKTOP |
| Intel Core 6–10 dizüstü | SSDT-EC-USBX-LAPTOP |
| Intel Core 4–10 masaüstü veya dizüstü | SSDT-PLUG-DRTNIA |
| Intel Core 8–9 masaüstü ve B360, H310, H370 veya Z390 | SSDT-PMC |
| Ryzen masaüstü ve B550 veya A520 | SSDT-CPUR |
| Intel Core 12–14 masaüstü | SSDT-PLUG-ALT, başlangıçta devre dışı |

`prepare` seçilen tabloları EFI/OC/ACPI altına kopyalar ve config.plist içindeki ACPI/Add listesini oluşturur. PLUG-ALT, OpenCore arşivinden gelir. Diğerleri [sabitlenmiş Dortania dosyalarıdır](acpi.json). İndirilen içeriğin SHA-256 değeri, SSDT imzası, uzunluğu ve ACPI sağlama toplamı kontrol edilir.

Bunlar [platforma göre seçilen hazır tablolar](https://dortania.github.io/Getting-Started-With-ACPI/ssdt-platform.html). Asistan DSDT çözümlemez. ACPI nesne yollarını ve mevcut tablolarla çakışmaları denetleyin. Özellikle PLUG-ALT için işlemci nesne türü ve CP00 adı kontrol edilmelidir. Dizüstü ekran parlaklığı ve dokunmatik yüzey gibi aygıtlar için ek tablolar gerekebilir.

### SMBIOS seçimi ve gizlilik

[Model seçimi](https://dortania.github.io/OpenCore-Install-Guide/extras/smbios-support.html) kasa türünü, CPU neslini ve bazı profillerde AMD ekran kartı eşleşmesini kullanır. Örneğin 8–9. nesil Intel masaüstünde iMac19,1, 10. nesilde iMac20,1 veya iMac20,2 seçilir. Desteklenen Radeon adayına sahip Ryzen ve 11–14. nesil Intel masaüstlerinde hedefe göre MacPro7,1 veya iMacPro1,1 kullanılır. Seçili Intel dizüstülerde MacBookPro profilleri bulunur.

`--macos` belirtildiğinde modelin sürüm aralığı denetlenir. [Sequoia](https://support.apple.com/en-us/120282) ve [Tahoe](https://support.apple.com/en-us/122867) listeleri farklıdır. Sürüm belirtilmezse bu filtre uygulanmaz. Eşleşme yoksa `manual`, sürüm uygun değilse `target_mismatch` gösterilir. Her iki durumda PlatformInfo otomasyonu kapalı ve kimlik alanları boş kalır.

**Üretilen config.plist dosyasını herkese açık paylaşmayın.** Eşleşme olduğunda yalnızca `prepare` adımı doğrulanmış OpenCore arşivindeki macserial ile seri numarası ve MLB üretir. UUID ve altı baytlık yerel ROM işletim sisteminin rastgele sayı kaynağından oluşturulur. Bu değerler report.json içine yazılmaz. Her yeni taslak yeni kimlik üretir. Mevcut kurulumun kimliğini güncellemelerde koruyun. Kimliklerin benzersizliği veya Apple servislerine uygunluğu doğrulanmaz.

## config.plist ve ocvalidate

`prepare`, SHA-256 ile kontrol edilmiş OpenCore 1.0.8 arşivinin Sample.plist dosyasını temel alır. Örnek ACPI, PCI, kext, yama ve araç girdilerini temizler. Kext paketlerinin Info.plist dosyalarını ve çalıştırılabilir dosya yollarını kontrol eder. Kernel/Add listesinde Lilu ilk sıradadır. UEFI/Drivers bölümüne OpenRuntime ve OpenHfsPlus eklenir.

- AMD Ryzen ve Threadripper için DummyPowerManagement etkinleştirilir. AMD çekirdek yamaları otomatik eklenmez.
- Aday AMD Navi kartında WhateverGreen seçilmişse `agdpmod=pikera` eklenir. Diğer profillerde temel argümanlar `-v keepsyms=1` olarak kalır.
- İmzasız taslak için Vault değeri Optional olur. Platforma özel BIOS ayarları, USB haritası ve işlemci yamaları ayrıca hazırlanmalıdır.

Aynı arşivden işletim sistemine uygun [ocvalidate](https://github.com/acidanthera/OpenCorePkg/tree/1.0.8/Utilities/ocvalidate) geçici klasörde çalıştırılır. Linux üzerinde bu klasörde program çalıştırma izni gerekir. Başarılı işlemde EFI-draft/draft altında şu dosyalar bulunur.

- `EFI/OC/config.plist` üretilen yapılandırmadır.
- `Sample.plist` orijinal örnektir.
- `ocvalidate.log` doğrulayıcının çıktısıdır.
- `report.json` donanım, seçilen paketler ve validation sonucunu içerir. Paylaşmadan önce inceleyin.

Doğrulayıcı hata döndürürse komut başarısız olur. Dosyalar ve varsa günlük `incomplete` klasöründe kalır. Başarılı doğrulama yapılandırmanın OpenCore kurallarına uyduğunu gösterir. Donanımda açılış garantisi vermez ve `boot_ready` değeri false kalır.

## macOS sürüm denetimi

scan, prepare ve analyze komutlarının sonunda isteğe bağlı `--macos 12.1` veya `--macos 10.15.1` kullanılabilir. `analyze` kaydedilen raporun donanımını çevrimdışı değerlendirir. Sürüm belirtilmezse rapordaki hedefi korur. Hedef yoksa sürüm filtresi uygulanmaz.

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
| motherboard | Anakart adından yonga seti tahmini. B550 ve A520 için SSDT-CPUR, bazı Intel 300 serisi kartlarda SSDT-PMC kontrolü önerilir. Seçilen SSDT dosyaları yalnızca taslak EFI dizinine yazılır. |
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

[Donanım sınırlarını](https://dortania.github.io/OpenCore-Install-Guide/macos-limits.html) ve [kext seçimini](https://dortania.github.io/OpenCore-Install-Guide/ktext.html) kontrol edin. ACPI ve SMBIOS eşleşmelerini denetleyin. USB haritası ve işlemci yamalarını tamamlayın. Yapılandırmayı aynı [OpenCore](https://github.com/acidanthera/OpenCorePkg) sürümünün ocvalidate aracıyla denetleyin.

## Katkı

~~~sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
~~~

Yeni PCI kurallarına kaynak bağlantısı ve eşleşmeyen bir cihazı da kapsayan test ekleyin. Gerçek seri numarası, ağ adresi veya kişisel rapor göndermeyin. Arşiv testi isteğe bağlıdır. Katalogdaki her dosyayı target altında paket adıyla (örneğin target/OpenCore.zip) saklayın. acpi.json dosyasındaki AML dosyalarını da kendi adlarıyla target dizinine indirdikten sonra `cargo test --locked -- --include-ignored` çalıştırın.

## Yazı tipleri

Arayüz [Inter 4.1](https://github.com/rsms/inter/releases/tag/v4.1) Regular, Medium ve SemiBold dosyalarını uygulamaya gömer. Sistem genelinde font kurulumu gerekmez. Inter, [SIL Open Font License 1.1](assets/fonts/LICENSE.txt) kapsamındadır. Yeniden dağıtımda lisans metnini pakete ekleyin.

## Lisans

Asistan [GNU GPL v3.0 only](LICENSE) ile lisanslanmıştır. Harici paketler kendi lisanslarına tabidir ve kaynak depoya dahil edilmez.
