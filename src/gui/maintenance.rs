// SPDX-License-Identifier: GPL-3.0-only
use super::*;
use crate::efi::{self, Job, Volume};

#[derive(Default)]
pub(super) struct Maintenance {
    pub list: Vec<Volume>,
    pub result: String,
    update: bool,
    source: Option<Volume>,
    target: Option<Volume>,
    rows: Vec<String>,
    core: bool,
    kexts: bool,
    confirmed: bool,
}
impl Wizard {
    pub(super) fn maintenance_ui(&mut self, ui: &mut Ui) {
        let mut scan = false;
        let mut run = None;
        let m = &mut self.maintenance;
        if !m.result.is_empty() {
            ui.colored_label(GREEN, &m.result);
        }
        card(ui, |ui| {
            title(
                ui,
                crate::lang::pick("1   İşlem seçimi", "1   Choose an operation"),
            );
            ui.horizontal_wrapped(|ui| {
                for (update, label) in [
                    (
                        false,
                        crate::lang::pick(
                            "USB’den sistem EFI’sine aktar",
                            "Transfer USB to system EFI",
                        ),
                    ),
                    (
                        true,
                        crate::lang::pick("OpenCore ve kext güncelle", "Update OpenCore and kexts"),
                    ),
                ] {
                    if ui
                        .selectable_label(
                            m.update == update,
                            RichText::new(label).font(medium(15.)),
                        )
                        .clicked()
                    {
                        *m = Maintenance {
                            update,
                            list: std::mem::take(&mut m.list),
                            ..Default::default()
                        };
                    }
                }
            });
            hint(
                ui,
                if cfg!(windows) {
                    crate::lang::pick(
                        "Yönetici olarak çalıştırın. FAT32 USB ve GPT sistem EFI bölümleri (ESP) listelenir.",
                        "Run as administrator. FAT32 USB drives and GPT EFI system partitions (ESP) are listed.",
                    )
                } else {
                    crate::lang::pick(
                        "FAT32 USB ve GPT sistem EFI bölümünü bağlayın. Hedefte yazma izni gerekir.",
                        "Mount the FAT32 USB and GPT EFI system partition. Write access to the target is required.",
                    )
                },
            );
            scan = button(
                ui,
                crate::lang::pick("Bölümleri tara", "Scan partitions"),
                Glyph::Refresh,
                false,
            )
            .clicked();
        });
        if !m.list.is_empty() {
            card(ui, |ui| {
                title(
                    ui,
                    if m.update {
                        crate::lang::pick("2   Güncellenecek EFI", "2   EFI to update")
                    } else {
                        crate::lang::pick(
                            "2   Çalışan USB ve hedef sistem bölümü",
                            "2   Working USB and target system partition",
                        )
                    },
                );
                if !m.update {
                    hint(
                        ui,
                        crate::lang::pick(
                            "Kaynak • macOS’u başarıyla başlattığınız USB",
                            "Source • USB that successfully booted macOS",
                        ),
                    );
                    for v in m.list.iter().filter(|v| v.usb) {
                        if ui
                            .selectable_label(m.source.as_ref() == Some(v), v.label())
                            .clicked()
                        {
                            m.source = Some(v.clone());
                            m.confirmed = false;
                        }
                    }
                    ui.separator();
                    hint(
                        ui,
                        crate::lang::pick(
                            "Hedef • macOS diskinin EFI bölümü",
                            "Target • EFI partition on the macOS disk",
                        ),
                    );
                }
                for v in m.list.iter().filter(|v| m.update || !v.usb) {
                    if ui
                        .selectable_label(m.target.as_ref() == Some(v), v.label())
                        .clicked()
                    {
                        m.target = Some(v.clone());
                        m.confirmed = false;
                        m.rows.clear();
                        m.result.clear();
                        if m.update {
                            if !v.root.join("EFI/OC/config.plist").is_file() {
                                m.target = None;
                                self.error = crate::lang::pick(
                                    "Bu bölümde OpenCore yapılandırması bulunamadı.",
                                    "No OpenCore configuration on this partition.",
                                )
                                .into();
                            } else {
                                match efi::inventory(&v.root) {
                                    Ok(rows) => {
                                        m.rows = rows;
                                        self.error.clear();
                                    }
                                    Err(e) => {
                                        m.target = None;
                                        self.error = e.to_string();
                                    }
                                }
                            }
                        }
                    }
                }
            });
        }
        if let Some(dst) = m.target.clone()
            && let Some(src) = if m.update {
                Some(dst.clone())
            } else {
                m.source.clone()
            }
        {
            card(ui, |ui| {
                title(
                    ui,
                    crate::lang::pick("3   Değişiklikleri denetle", "3   Review changes"),
                );
                if m.update {
                    for row in &m.rows {
                        ui.label(row);
                    }
                    let old = (m.core, m.kexts);
                    controls::confirm(
                        ui,
                        &mut m.core,
                        crate::lang::pick(
                            "OpenCore ve eşleşen EFI sürücülerini katalog sürümüne getir",
                            "Install the catalog version of OpenCore and matching EFI drivers",
                        ),
                    );
                    if m.core {
                        ui.colored_label(GOLD,crate::lang::pick("Mevcut OpenCore sürümü kesin belirlenemiyor. Daha yeni bir sürüm kuruluysa sürüm düşebilir.", "The installed OpenCore version could not be confirmed. A newer installation may be downgraded."));
                    }
                    controls::confirm(
                        ui,
                        &mut m.kexts,
                        crate::lang::pick(
                            "Yalnızca daha eski, desteklenen kext paketlerini güncelle",
                            "Only update supported kexts with older versions",
                        ),
                    );
                    if old != (m.core, m.kexts) {
                        m.confirmed = false;
                    }
                    hint(
                        ui,
                        crate::lang::pick(
                            "config.plist, SMBIOS ve ACPI korunur. Güncellemeyi önce USB’de sınayın.",
                            "Preserves config.plist, SMBIOS and ACPI. Test on USB first.",
                        ),
                    );
                } else {
                    ui.label(crate::local_format!(
                        "Kaynak • {}",
                        "Source • {}",
                        src.label()
                    ));
                    hint(
                        ui,
                        crate::lang::pick(
                            "USB’deki OC klasörü yapılandırmasıyla birlikte aktarılır. Diğer klasörler kopyalanmaz.",
                            "Copies the USB’s OC folder and configuration. Other folders stay on the USB.",
                        ),
                    );
                }
                ui.label(crate::local_format!(
                    "Hedef • {}",
                    "Target • {}",
                    dst.label()
                ));
                ui.colored_label(GOLD,crate::lang::pick("EFI/OC ve EFI/BOOT/BOOTx64.efi değişebilir. Önceki dosyalar hedef kökündeki HI-backup klasörüne taşınır. Çalışan USB’yi saklayın.", "EFI/OC and EFI/BOOT/BOOTx64.efi may change. Previous files move to HI-backup at the volume root. Keep your working USB."));
                controls::confirm(
                    ui,
                    &mut m.confirmed,
                    crate::lang::pick(
                        "Hedefi doğruladım ve önyükleme dosyalarının değiştirilmesini onaylıyorum.",
                        "I verified the target and approve changing the boot files.",
                    ),
                );
                if ui
                    .add_enabled_ui(m.confirmed && (!m.update || m.core || m.kexts), |ui| {
                        button(
                            ui,
                            if m.update {
                                crate::lang::pick("Güncellemeyi uygula", "Apply update")
                            } else {
                                crate::lang::pick("EFI’yi aktar", "Transfer EFI")
                            },
                            Glyph::Save,
                            true,
                        )
                    })
                    .inner
                    .clicked()
                {
                    run = Some((
                        src,
                        dst,
                        if m.update {
                            Job::Update {
                                core: m.core,
                                kexts: m.kexts,
                            }
                        } else {
                            Job::Transfer
                        },
                    ));
                }
            });
        }
        if scan || run.is_some() {
            self.error.clear();
            *m = Maintenance {
                update: m.update,
                ..Default::default()
            };
            self.start(
                ui.ctx(),
                crate::lang::pick("EFI bölümleri denetleniyor…", "Checking EFI partitions…"),
                move |tx, ctx| {
                    if let Some((src, dst, job)) = run {
                        Ok(Event::Maintained(efi::apply(&src, &dst, job, |s| {
                            let _ = tx.send(Event::Progress(s.into()));
                            ctx.request_repaint();
                        })?))
                    } else {
                        Ok(Event::Volumes(efi::volumes()?))
                    }
                },
            );
        }
    }
}
