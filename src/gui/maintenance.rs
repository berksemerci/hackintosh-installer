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
            title(ui, "1   İşlem seçimi");
            ui.horizontal_wrapped(|ui| {
                for (update, label) in [
                    (false, "USB’den sistem EFI’sine aktar"),
                    (true, "OpenCore ve kext güncelle"),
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
                    "Yönetici olarak çalıştırın. FAT32 USB ve GPT sistem EFI bölümleri (ESP) listelenir."
                } else {
                    "FAT32 USB ve GPT sistem EFI bölümünü bağlayın. Hedefte yazma izni gerekir."
                },
            );
            scan = button(ui, "Bölümleri tara", Glyph::Refresh, false).clicked();
        });
        if !m.list.is_empty() {
            card(ui, |ui| {
                title(
                    ui,
                    if m.update {
                        "2   Güncellenecek EFI"
                    } else {
                        "2   Çalışan USB ve hedef sistem bölümü"
                    },
                );
                if !m.update {
                    hint(ui, "Kaynak • macOS’u başarıyla başlattığınız USB");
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
                    hint(ui, "Hedef • macOS diskinin EFI bölümü");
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
                                self.error =
                                    "Bu bölümde OpenCore yapılandırması bulunamadı.".into();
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
                title(ui, "3   Değişiklikleri denetle");
                if m.update {
                    for row in &m.rows {
                        ui.label(row);
                    }
                    let old = (m.core, m.kexts);
                    controls::confirm(
                        ui,
                        &mut m.core,
                        "OpenCore ve eşleşen EFI sürücülerini katalog sürümüne getir",
                    );
                    if m.core {
                        ui.colored_label(GOLD,"Mevcut OpenCore sürümü kesin belirlenemiyor. Daha yeni bir sürüm kuruluysa sürüm düşebilir.");
                    }
                    controls::confirm(
                        ui,
                        &mut m.kexts,
                        "Yalnızca daha eski, desteklenen kext paketlerini güncelle",
                    );
                    if old != (m.core, m.kexts) {
                        m.confirmed = false;
                    }
                    hint(
                        ui,
                        "config.plist, SMBIOS ve ACPI korunur. Güncellemeyi önce USB’de sınayın.",
                    );
                } else {
                    ui.label(format!("Kaynak • {}", src.label()));
                    hint(
                        ui,
                        "USB’deki OC klasörü yapılandırmasıyla birlikte aktarılır. Recovery dosyaları kopyalanmaz.",
                    );
                }
                ui.label(format!("Hedef • {}", dst.label()));
                ui.colored_label(GOLD,"EFI/OC ve EFI/BOOT/BOOTx64.efi değişebilir. Önceki dosyalar hedef kökündeki HI-backup klasörüne taşınır. Çalışan USB’yi saklayın.");
                controls::confirm(
                    ui,
                    &mut m.confirmed,
                    "Hedefi doğruladım ve önyükleme dosyalarının değiştirilmesini onaylıyorum.",
                );
                if ui
                    .add_enabled_ui(m.confirmed && (!m.update || m.core || m.kexts), |ui| {
                        button(
                            ui,
                            if m.update {
                                "Güncellemeyi uygula"
                            } else {
                                "EFI’yi aktar"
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
                "EFI bölümleri denetleniyor…",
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
