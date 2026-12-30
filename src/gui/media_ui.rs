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

        let mut refresh = false;
        let mut build = None;
        let mut scan = false;
        let mut erase = None;
        let m = &mut self.media;
        if !m.result.is_empty() {
            ui.colored_label(GREEN, &m.result);
        }
        card(ui, |ui| {
            title(ui, crate::lang::pick("1   EFI taslağı", "1   EFI draft"));
            hint(
                ui,
                crate::lang::pick(
                    "Önce EFI hazırlığını tamamlayın veya report.json ve EFI içeren bir draft klasörü seçin.",
                    "Complete EFI setup first or choose a draft folder containing report.json and EFI.",
                ),
            );
            ui.horizontal(|ui| {
                if field_box(
                    ui,
                    &mut m.root,
                    crate::lang::pick("draft klasörü", "Draft folder"),
                    Glyph::Folder,
                    ui.available_width() - 160.,
                    false,
                )
                .changed()
                {
                    m.result.clear();
                    m.reset_target();
                }
                if button(
                    ui,
                    crate::lang::pick("Taslak seç", "Choose draft"),
                    Glyph::Folder,
                    false,
                )
                .clicked()
                {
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
            ui.colored_label(
                RED,
                crate::lang::pick("Taslak raporu bulunamadı.", "Draft report not found."),
            );
            return;
        };
        let Some(version) = report["target_macos"].as_str() else {
            ui.colored_label(
                RED,
                crate::lang::pick(
                    "Sürüm seçilerek oluşturulmuş bir taslak gerekli.",
                    "Select a draft prepared with a target macOS version.",
                ),
            );
            return;
        };
        {
            card(ui, |ui| {
                title(ui, &format!("2   OpenCore USB • macOS {version}"));
                hint(
                    ui,
                    crate::lang::pick(
                        "Yalnızca EFI yazılır. Uygulama macOS veya DMG indirmez. Açılış için ayrı bir yükleyici ya da yapılandırılmış UEFI ağ kaynağı gerekir.",
                        "Writes EFI only. This app never downloads macOS or DMG files. Boot from separate installation media or a configured UEFI network source.",
                    ),
                );
                if report["advice"]["status"] == "blocked" {
                    ui.colored_label(RED, field(&report["advice"]["reason"]));
                }
                controls::confirm(
                    ui,
                    &mut m.confirmed,
                    crate::lang::pick(
                        "EFI ayarlarını ve hedefi kontrol ettim. Açılış garantisi olmadığını biliyorum.",
                        "I checked the EFI settings and target. I understand booting is not guaranteed.",
                    ),
                );
                ui.separator();
                title(ui, crate::lang::pick("Disk görüntüsü", "Disk image"));
                hint(
                    ui,
                    crate::lang::pick(
                        "Taslakta yeni OpenCore.img oluşturur. Fiziksel diske yazmaz.",
                        "Creates OpenCore.img in the draft folder without writing to a physical disk.",
                    ),
                );
                if ui
                    .add_enabled_ui(m.confirmed, |ui| {
                        button(
                            ui,
                            crate::lang::pick("Görüntü oluştur", "Create image"),
                            Glyph::Disk,
                            false,
                        )
                    })
                    .inner
                    .clicked()
                {
                    build = Some((root.join("OpenCore.img"), false));
                }
                ui.separator();
                title(
                    ui,
                    crate::lang::pick("Bağlı FAT32 USB", "Mounted FAT32 USB"),
                );
                hint(
                    ui,
                    crate::lang::pick(
                        "Yalnızca USB üzerinden bağlı FAT32 bölümleri gösterilir. Mevcut EFI dizininin üzerine yazılmaz. Dosyalarınızı önceden yedekleyin.",
                        "Only mounted FAT32 USB partitions appear here. The existing EFI folder is preserved. Back up your files first.",
                    ),
                );
                refresh = button(
                    ui,
                    crate::lang::pick("USB listele", "List USB drives"),
                    Glyph::Refresh,
                    false,
                )
                .clicked();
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
                            button(
                                ui,
                                crate::lang::pick("Seçili USB’ye yaz", "Write to selected USB"),
                                Glyph::Save,
                                true,
                            )
                        })
                        .inner
                        .clicked()
                {
                    build = Some((target.clone(), true));
                }
            });
            card(ui, |ui| {
                title(
                    ui,
                    crate::lang::pick(
                        "Otomatik bölümleme ve biçimlendirme",
                        "Automatic partitioning and formatting",
                    ),
                );
                ui.colored_label(RED,crate::lang::pick("Tüm bölümler ve dosyalar silinir. Önce yedek alın. Taslağı başka bir diskte tutun.", "All partitions and files will be erased. Back up first and keep the draft on another disk."));
                hint(
                    ui,
                    if cfg!(windows) {
                        crate::lang::pick(
                            "Yönetici yetkisi gerekir. MBR ve en fazla 30 GiB etkin FAT32 bölümü oluşturulur.",
                            "Administrator access required. Creates an MBR with an active FAT32 partition up to 30 GiB.",
                        )
                    } else {
                        crate::lang::pick(
                            "USB bölümlerini ayırın. Aygıta yazma izni gerekir. MBR ve kurulum dosyaları boyutunda FAT32 bölümü oluşturulur.",
                            "Unmount USB partitions first. Device write access required. Creates an MBR with a FAT32 partition sized to the installer files.",
                        )
                    },
                );
                scan = button(
                    ui,
                    crate::lang::pick("Fiziksel USB disklerini tara", "Scan physical USB drives"),
                    Glyph::Refresh,
                    false,
                )
                .clicked();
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
                    ui.colored_label(
                        RED,
                        crate::local_format!(
                            "Silinecek disk: {}",
                            "Disk to erase: {}",
                            disk.label()
                        ),
                    );
                    ui.label(crate::local_format!(
                        "Onay için {} yazın.",
                        "Type {} to confirm.",
                        disk.code()
                    ));
                    field_box(
                        ui,
                        &mut m.code,
                        crate::lang::pick("Silme kodu", "Erase code"),
                        Glyph::Disk,
                        220.,
                        false,
                    );
                    controls::confirm(
                        ui,
                        &mut m.consent,
                        crate::lang::pick(
                            "Hedefi ve EFI ayarlarını kontrol ettim. Diskin tamamının silinmesini onaylıyorum.",
                            "I checked the target and EFI settings. I approve erasing the entire disk.",
                        ),
                    );
                    if ui
                        .add_enabled_ui(m.consent && m.code == disk.code(), |ui| {
                            button(
                                ui,
                                crate::lang::pick(
                                    "Diski sil ve kurulum USB’si oluştur",
                                    "Erase disk and create installation USB",
                                ),
                                Glyph::Disk,
                                true,
                            )
                        })
                        .inner
                        .clicked()
                    {
                        erase = Some((disk.clone(), m.code.clone()));
                    }
                }
            });
        }
        if !refresh && !scan && erase.is_none() && build.is_none() {
            return;
        }
        m.result.clear();
        m.reset_target();
        self.error.clear();
        self.start(
            &ctx,
            crate::lang::pick("Medya hazırlanıyor…", "Preparing media…"),
            move |tx, ctx| {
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
                        crate::lang::pick(
                            "USB doğrulandı. Güvenle çıkarıp yeniden takın.",
                            "USB verified. Safely eject and reconnect it.",
                        )
                        .into(),
                    ));
                }
                if let Some((dest, usb)) = build {
                    crate::media::build(&root, &dest, usb, progress)?;
                    return Ok(Event::Media(crate::local_format!(
                        "Yazma ve geri okuma tamamlandı • {}",
                        "Write and readback complete • {}",
                        dest.display()
                    )));
                }
                Ok(Event::Drives(crate::media::drives()?))
            },
        );
    }
}
impl Media {
    pub fn set_disks(&mut self, list: Vec<Disk>) {
        self.reset_target();
        self.result = if list.is_empty() {
            crate::lang::pick(
                "Uygun USB disk bulunamadı. Linux’ta bağlı bölümleri ayırın.",
                "No eligible USB disks. On Linux, unmount the partitions first.",
            )
            .into()
        } else {
            crate::local_format!(
                "{} fiziksel USB disk bulundu.",
                "{} physical USB disks found.",
                list.len()
            )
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
            crate::lang::pick("Bağlı FAT32 USB bulunamadı.", "No mounted FAT32 USB found.").into()
        } else {
            crate::local_format!(
                "{} USB bölümü bulundu.",
                "{} USB partitions found.",
                list.len()
            )
        };
        self.drives = list;
        self.target = None;
        self.confirmed = false;
    }
}
