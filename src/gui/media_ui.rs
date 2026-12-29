// SPDX-License-Identifier: GPL-3.0-only
use super::*;
use crate::media::format::{self, Disk};

#[derive(Default)]
pub(super) struct Media {
    pub root: String,
    pub browsing: bool,
    drives: Vec<PathBuf>,
    target: Option<PathBuf>,
    confirmed: bool,
    disks: Vec<Disk>,
    selected: Option<Disk>,
    code: String,
    consent: bool,
    pub result: String,
}
impl Wizard {
    pub(super) fn media_ui(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let mut download = false;
        let mut refresh = false;
        let mut build = None;
        let mut scan = false;
        let mut erase = None;
        let m = &mut self.media;
        if !m.result.is_empty() {
            ui.colored_label(GREEN, &m.result);
        }
        card(ui, |ui| {
            title(ui, "1   EFI taslağı");
            hint(
                ui,
                "Önce EFI hazırlığını tamamlayın veya report.json ve EFI içeren bir draft klasörü seçin.",
            );
            ui.horizontal(|ui| {
                if field_box(
                    ui,
                    &mut m.root,
                    "draft klasörü",
                    Glyph::Folder,
                    ui.available_width() - 160.,
                    false,
                )
                .changed()
                {
                    m.result.clear();
                    m.reset_target();
                }
                if button(ui, "Taslak seç", Glyph::Folder, false).clicked() {
                    m.browsing = true;
                    let mut picker = Picker::new(ui.ctx(), Mode::Folder, &m.root);
                    picker.media = true;
                    self.picker = Some(picker);
                }
            });
        });
        let root = PathBuf::from(m.root.trim());
        if !root.is_absolute() {
            return;
        }
        let Some(report) = std::fs::read(root.join("report.json"))
            .ok()
            .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
        else {
            ui.colored_label(RED, "Taslak raporu bulunamadı.");
            return;
        };
        let Some(version) = report["target_macos"].as_str() else {
            ui.colored_label(RED, "Sürüm seçilerek oluşturulmuş bir taslak gerekli.");
            return;
        };
        let ready = crate::recovery::FILES
            .iter()
            .all(|name| root.join(crate::recovery::DIR).join(name).is_file());
        card(ui, |ui| {
            title(ui, &format!("2   macOS {version} Recovery"));
            if ready {
                pill(ui, "Dosyalar bulundu", GREEN);
                hint(ui, "Yazmadan önce görüntü ve parça imzaları denetlenir.");
            } else {
                hint(
                    ui,
                    "Apple sunucularından indirmek için Python 3.8+ ve 2 GiB boş alan gerekir. Apple farklı bir alt sürüm sunabilir. Tahoe profili en yeni sürümü ister.",
                );
                download = button(ui, "Recovery indir", Glyph::Save, true).clicked();
            }
        });
        if ready {
            card(ui, |ui| {
                title(ui, "3   Kurulum medyası");
                hint(
                    ui,
                    "İnternet gerektiren UEFI kurtarma ortamı oluşturulur. Tam macOS yükleyicisi içermez.",
                );
                if report["advice"]["status"] == "blocked" {
                    ui.colored_label(RED, field(&report["advice"]["reason"]));
                }
                controls::confirm(
                    ui,
                    &mut m.confirmed,
                    "EFI ayarlarını ve hedefi kontrol ettim. Açılış garantisi olmadığını biliyorum.",
                );
                ui.separator();
                title(ui, "Disk görüntüsü");
                hint(
                    ui,
                    "Taslakta yeni OpenCore.img oluşturur. Fiziksel diske yazmaz.",
                );
                if ui
                    .add_enabled_ui(m.confirmed, |ui| {
                        button(ui, "Görüntü oluştur", Glyph::Disk, false)
                    })
                    .inner
                    .clicked()
                {
                    build = Some((root.join("OpenCore.img"), false));
                }
                ui.separator();
                title(ui, "Bağlı FAT32 USB");
                hint(
                    ui,
                    "Yalnızca USB üzerinden bağlı FAT32 bölümleri gösterilir. Mevcut EFI ve Recovery dizinlerinin üzerine yazılmaz. Dosyalarınızı önceden yedekleyin.",
                );
                refresh = button(ui, "USB listele", Glyph::Refresh, false).clicked();
                for path in &m.drives {
                    if ui
                        .selectable_label(
                            m.target.as_ref() == Some(path),
                            path.display().to_string(),
                        )
                        .clicked()
                    {
                        m.target = Some(path.clone());
                        m.confirmed = false;
                    }
                }
                if let Some(target) = &m.target
                    && ui
                        .add_enabled_ui(m.confirmed, |ui| {
                            button(ui, "Seçili USB’ye yaz", Glyph::Save, true)
                        })
                        .inner
                        .clicked()
                {
                    build = Some((target.clone(), true));
                }
            });
            card(ui, |ui| {
                title(ui, "Otomatik bölümleme ve biçimlendirme");
                ui.colored_label(RED,"Tüm bölümler ve dosyalar silinir. Önce yedek alın. Taslağı başka bir diskte tutun.");
                hint(
                    ui,
                    if cfg!(windows) {
                        "Yönetici yetkisi gerekir. MBR ve en fazla 30 GiB etkin FAT32 bölümü oluşturulur."
                    } else {
                        "USB bölümlerini ayırın. Aygıta yazma izni gerekir. MBR ve kurulum dosyaları boyutunda FAT32 bölümü oluşturulur."
                    },
                );
                scan = button(ui, "Fiziksel USB disklerini tara", Glyph::Refresh, false).clicked();
                for disk in &m.disks {
                    if ui
                        .selectable_label(m.selected.as_ref() == Some(disk), disk.label())
                        .clicked()
                    {
                        m.selected = Some(disk.clone());
                        m.code.clear();
                        m.consent = false;
                        m.confirmed = false;
                    }
                }
                if let Some(disk) = &m.selected {
                    ui.separator();
                    ui.colored_label(RED, format!("Silinecek disk: {}", disk.label()));
                    ui.label(format!("Onay için {} yazın.", disk.code()));
                    field_box(ui, &mut m.code, "Silme kodu", Glyph::Disk, 220., false);
                    controls::confirm(
                        ui,
                        &mut m.consent,
                        "Hedefi ve EFI ayarlarını kontrol ettim. Diskin tamamının silinmesini onaylıyorum.",
                    );
                    if ui
                        .add_enabled_ui(m.consent && m.code == disk.code(), |ui| {
                            button(ui, "Diski sil ve kurulum USB’si oluştur", Glyph::Disk, true)
                        })
                        .inner
                        .clicked()
                    {
                        erase = Some((disk.clone(), m.code.clone()));
                    }
                }
            });
        }
        if !download && !refresh && !scan && erase.is_none() && build.is_none() {
            return;
        }
        m.result.clear();
        m.reset_target();
        self.error.clear();
        self.start(&ctx, "Medya hazırlanıyor…", move |tx, ctx| {
            let progress = |s: &str| {
                let _ = tx.send(Event::Progress(s.into()));
                ctx.request_repaint();
            };
            if scan {
                return Ok(Event::Disks(format::disks()?));
            }
            if let Some((disk, code)) = erase {
                format::prepare(&root, &disk, &code, progress)?;
                return Ok(Event::Media(
                    "USB doğrulandı. Güvenle çıkarıp yeniden takın.".into(),
                ));
            }
            if download {
                progress("Apple Recovery indiriliyor ve doğrulanıyor…");
                crate::recovery::run(&root, &crate::recovery::archive(&root)?, true)?;
                return Ok(Event::Media("Recovery doğrulandı.".into()));
            }
            if let Some((dest, usb)) = build {
                crate::media::build(&root, &dest, usb, progress)?;
                return Ok(Event::Media(format!(
                    "Yazma ve geri okuma tamamlandı • {}",
                    dest.display()
                )));
            }
            Ok(Event::Drives(crate::media::drives()?))
        });
    }
}
impl Media {
    pub fn set_disks(&mut self, list: Vec<Disk>) {
        self.reset_target();
        self.result = if list.is_empty() {
            "Uygun USB disk bulunamadı. Linux’ta bağlı bölümleri ayırın.".into()
        } else {
            format!("{} fiziksel USB disk bulundu.", list.len())
        };
        self.disks = list;
    }
    pub fn reset_target(&mut self) {
        self.selected = None;
        self.disks.clear();
        self.code.clear();
        self.consent = false;
        self.drives.clear();
        self.target = None;
        self.confirmed = false;
    }
    pub fn set_drives(&mut self, list: Vec<PathBuf>) {
        self.result = if list.is_empty() {
            "Bağlı FAT32 USB bulunamadı.".into()
        } else {
            format!("{} USB bölümü bulundu.", list.len())
        };
        self.drives = list;
        self.target = None;
        self.confirmed = false;
    }
}
