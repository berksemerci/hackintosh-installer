// SPDX-License-Identifier: GPL-3.0-only
use super::*;
use controls::glyph;
use std::fs;

#[derive(PartialEq, Clone, Copy)]
pub(super) enum Mode {
    Folder,
    Report,
}
pub(super) enum Choice {
    Picked(Mode, PathBuf),
    Cancel,
}

struct Entry {
    path: PathBuf,
    name: String,
    folder: bool,
}
pub(super) struct Picker {
    pub(super) guide: bool,
    pub(super) media: bool,
    mode: Mode,
    dir: PathBuf,
    address: String,
    search: String,
    filename: String,
    places: Vec<(String, PathBuf, Glyph)>,
    entries: Vec<Entry>,
    error: String,
    pending: Option<Receiver<std::io::Result<Vec<Entry>>>>,
}

fn list(dir: &Path, mode: Mode) -> std::io::Result<Vec<Entry>> {
    let mut rows = Vec::new();
    for entry in fs::read_dir(dir)?.flatten() {
        let path = entry.path();
        let folder = path.is_dir();
        if !folder
            && (mode == Mode::Folder
                || path
                    .extension()
                    .is_none_or(|s| !s.eq_ignore_ascii_case("json")))
        {
            continue;
        }
        rows.push(Entry {
            name: entry.file_name().to_string_lossy().into_owned(),
            path,
            folder,
        });
    }
    rows.sort_by_cached_key(|r| (!r.folder, r.name.to_lowercase()));
    Ok(rows)
}

fn report_path(dir: &Path, name: &str) -> Result<PathBuf> {
    let name = name.trim();
    if name.is_empty()
        || name.starts_with('.')
        || name.contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|'])
        || name.ends_with('.')
    {
        return Err(
            crate::lang::pick("Yalnızca bir dosya adı girin.", "Enter a filename only.").into(),
        );
    }
    let path = dir.join(if name.to_ascii_lowercase().ends_with(".json") {
        name.to_owned()
    } else {
        format!("{name}.json")
    });
    if path.try_exists()? {
        return Err(crate::lang::pick(
            "Bu dosya zaten var. Farklı bir ad seçin.",
            "This file already exists. Choose a different name.",
        )
        .into());
    }
    Ok(path)
}
impl Picker {
    pub(super) fn new(ctx: &Context, mode: Mode, folder: &str) -> Self {
        let home =
            std::env::home_dir().unwrap_or_else(|| std::env::current_dir().unwrap_or_default());
        let mut places = vec![(
            crate::lang::pick("Ana dizin", "Home").to_string(),
            home.clone(),
            Glyph::Home,
        )];
        for (path, label) in [
            ("Desktop", crate::lang::pick("Masaüstü", "Desktop")),
            ("Downloads", crate::lang::pick("İndirilenler", "Downloads")),
            ("Documents", crate::lang::pick("Belgeler", "Documents")),
        ] {
            let dir = home.join(path);
            if dir.is_dir() {
                places.push((label.to_owned(), dir, Glyph::Folder));
            }
        }
        if let Ok(dir) = std::env::current_dir() {
            places.push((
                crate::lang::pick("Çalışma dizini", "Working directory").into(),
                dir,
                Glyph::Folder,
            ));
        }
        #[cfg(windows)]
        for ch in 'C'..='Z' {
            let dir = PathBuf::from(format!("{ch}:\\"));
            if dir.is_dir() {
                places.push((
                    crate::local_format!("Disk {ch}", "Drive {ch}"),
                    dir,
                    Glyph::Disk,
                ));
            }
        }
        #[cfg(unix)]
        places.push((
            crate::lang::pick("Dosya sistemi", "File system").into(),
            "/".into(),
            Glyph::Disk,
        ));
        let mut picker = Self {
            guide: false,
            media: false,
            mode,
            dir: PathBuf::new(),
            address: String::new(),
            search: String::new(),
            filename: crate::lang::pick("donanim-raporu.json", "hardware-report.json").into(),
            places,
            entries: vec![],
            error: String::new(),
            pending: None,
        };
        let initial = Path::new(folder);
        picker.go(
            ctx,
            if initial.is_absolute() && initial.is_dir() {
                initial.to_path_buf()
            } else {
                home
            },
        );
        picker
    }
    fn go(&mut self, ctx: &Context, dir: PathBuf) {
        if !dir.is_absolute() {
            self.error =
                crate::lang::pick("Tam klasör yolunu girin.", "Enter the full folder path.").into();
            return;
        }
        self.error.clear();
        self.search.clear();
        self.entries.clear();
        self.address = dir.display().to_string();
        self.dir = dir.clone();
        let (tx, rx) = mpsc::channel();
        self.pending = Some(rx);
        let ctx = ctx.clone();
        let mode = self.mode;
        thread::spawn(move || {
            let _ = tx.send(list(&dir, mode));
            ctx.request_repaint();
        });
    }
    pub(super) fn show(&mut self, ctx: &Context) -> Option<Choice> {
        if let Some(rx) = &self.pending
            && let Ok(data) = rx.try_recv()
        {
            match data {
                Ok(entries) => self.entries = entries,
                Err(e) => self.error = e.to_string(),
            }
            self.pending = None;
        }
        let mut answer = None;
        let mut next = None;
        let report = self.mode == Mode::Report;
        let dialog = egui::Modal::new("picker".into())
            .frame(
                Frame::new()
                    .fill(PANEL)
                    .inner_margin(20)
                    .corner_radius(18)
                    .stroke(Stroke::new(1_f32, LINE)),
            )
            .backdrop_color(C::from_black_alpha(175))
            .show(ctx, |ui| {
                ui.set_width((ctx.screen_rect().width() - 92.).min(810.));
                ui.horizontal(|ui| {
                    title(
                        ui,
                        if report {
                            crate::lang::pick("Donanım raporunu kaydet", "Save hardware report")
                        } else {
                            if self.media {
                                crate::lang::pick("EFI taslağını seçin", "Select EFI draft")
                            } else if self.guide {
                                crate::lang::pick(
                                    "Rehberin kaydedileceği klasör",
                                    "Save guide to folder",
                                )
                            } else {
                                crate::lang::pick(
                                    "EFI için ana klasör seçin",
                                    "Select parent folder for EFI",
                                )
                            }
                        },
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if button(ui, "", Glyph::Close, false)
                            .on_hover_text(crate::lang::pick("Kapat", "Close"))
                            .clicked()
                        {
                            answer = Some(Choice::Cancel);
                        }
                    });
                });
                ui.horizontal(|ui| {
                    if button(ui, "", Glyph::Up, false)
                        .on_hover_text(crate::lang::pick("Üst dizin", "Parent folder"))
                        .clicked()
                    {
                        next = self.dir.parent().map(Path::to_owned);
                    }
                    let w = ui.available_width() - 95.;
                    let addr = field_box(
                        ui,
                        &mut self.address,
                        crate::lang::pick("Klasör yolu", "Folder path"),
                        Glyph::Folder,
                        w,
                        false,
                    );
                    if button(ui, crate::lang::pick("Git", "Go"), Glyph::Next, false).clicked()
                        || (addr.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)))
                    {
                        next = Some(PathBuf::from(self.address.trim()));
                    }
                });
                let h = (ctx.screen_rect().height() - if report { 330. } else { 280. })
                    .clamp(150., 345.);
                ui.horizontal_top(|ui| {
                    ui.allocate_ui_with_layout(vec2(154., h), Layout::top_down(Align::Min), |ui| {
                        hint(ui, crate::lang::pick("Hızlı erişim", "Quick access"));
                        egui::ScrollArea::vertical()
                            .id_salt("places")
                            .max_height(h - 31.)
                            .show(ui, |ui| {
                                ui.spacing_mut().item_spacing.y = 4.;
                                for (label, path, icon) in &self.places {
                                    if entry_row(ui, label, *icon, self.dir == *path) {
                                        next = Some(path.clone());
                                    }
                                }
                            });
                    });
                    let (divider, _) = ui.allocate_exact_size(vec2(1., h), egui::Sense::hover());
                    ui.painter().rect_filled(divider, 0, LINE);
                    ui.vertical(|ui| {
                        ui.set_max_height(h);
                        field_box(
                            ui,
                            &mut self.search,
                            crate::lang::pick("Bu klasörde ara", "Search this folder"),
                            Glyph::Search,
                            ui.available_width(),
                            false,
                        );
                        let search = self.search.to_lowercase();
                        let rows: Vec<_> = self
                            .entries
                            .iter()
                            .filter(|e| e.name.to_lowercase().contains(&search))
                            .collect();
                        if self.pending.is_some() {
                            ui.spinner();
                        } else if rows.is_empty() {
                            hint(
                                ui,
                                crate::lang::pick("Gösterilecek öğe yok.", "Nothing to display."),
                            );
                        }
                        egui::ScrollArea::vertical()
                            .id_salt(("entries", &self.dir, &self.search))
                            .auto_shrink([false, false])
                            .max_height(h - 56.)
                            .show_rows(ui, 36., rows.len(), |ui, range| {
                                for i in range {
                                    let entry = rows[i];
                                    if entry_row(
                                        ui,
                                        &entry.name,
                                        if entry.folder {
                                            Glyph::Folder
                                        } else {
                                            Glyph::Save
                                        },
                                        false,
                                    ) {
                                        if entry.folder {
                                            next = Some(entry.path.clone());
                                        } else {
                                            self.filename = entry.name.clone();
                                        }
                                    }
                                }
                            });
                    });
                });
                ui.separator();
                if report {
                    ui.horizontal(|ui| {
                        hint(ui, crate::lang::pick("Dosya adı", "File name"));
                        field_box(
                            ui,
                            &mut self.filename,
                            crate::lang::pick("Rapor adı", "Report name"),
                            Glyph::Save,
                            ui.available_width(),
                            false,
                        );
                    });
                }
                if !self.error.is_empty() {
                    ui.colored_label(RED, &self.error);
                }
                ui.horizontal(|ui| {
                    if button(
                        ui,
                        crate::lang::pick("Vazgeç", "Cancel"),
                        Glyph::Back,
                        false,
                    )
                    .clicked()
                    {
                        answer = Some(Choice::Cancel);
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.add_enabled_ui(self.pending.is_none(), |ui| {
                            if button(
                                ui,
                                if report {
                                    crate::lang::pick("Raporu kaydet", "Save report")
                                } else {
                                    crate::lang::pick("Bu klasörü seç", "Select folder")
                                },
                                if report { Glyph::Save } else { Glyph::Check },
                                true,
                            )
                            .clicked()
                            {
                                let path = PathBuf::from(self.address.trim());
                                if !path.is_absolute() || !path.is_dir() {
                                    self.error = crate::lang::pick(
                                        "Geçerli bir klasör seçin.",
                                        "Choose a valid folder.",
                                    )
                                    .into();
                                } else if report {
                                    match report_path(&path, &self.filename) {
                                        Ok(file) => answer = Some(Choice::Picked(self.mode, file)),
                                        Err(e) => self.error = e.to_string(),
                                    }
                                } else {
                                    answer = Some(Choice::Picked(self.mode, path));
                                }
                            }
                        });
                    });
                });
            });
        #[cfg(test)]
        if ctx.cumulative_pass_nr() > 2 {
            assert!(
                dialog.response.rect.height() <= ctx.screen_rect().height(),
                "picker height {:?}",
                dialog.response.rect
            );
            assert!(
                dialog.response.rect.width() <= ctx.screen_rect().width(),
                "picker width {:?}",
                dialog.response.rect
            );
        }
        if dialog.should_close() {
            return Some(Choice::Cancel);
        }
        if let Some(path) = next {
            self.go(ctx, path);
        }
        answer
    }
}

fn entry_row(ui: &mut Ui, label: &str, symbol: Glyph, active: bool) -> bool {
    let (r, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), 36.), egui::Sense::click());
    let p = ui.painter_at(r);
    if active || response.hovered() || response.has_focus() {
        p.rect_filled(
            r,
            8,
            if active {
                C::from_rgb(228, 228, 255)
            } else {
                LINE
            },
        );
    }
    glyph(
        &p,
        r.left_center() + vec2(17., 0.),
        symbol,
        if active { MINT } else { BLUE },
    );
    p.text(
        r.left_center() + vec2(36., 0.),
        egui::Align2::LEFT_CENTER,
        label,
        egui::FontId::proportional(14.),
        if active { MINT } else { TEXT },
    );
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(label)
        .clicked()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn modal_fits_small_window() {
        for mode in [Mode::Report, Mode::Folder] {
            let ctx = Context::default();
            style(&ctx);
            let dir = tempfile::tempdir().unwrap();
            let mut picker = Picker::new(&ctx, mode, dir.path().to_str().unwrap());
            for _ in 0..6 {
                let input = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        vec2(750., 520.),
                    )),
                    ..Default::default()
                };
                let _ = ctx.run(input, |ctx| {
                    picker.show(ctx);
                });
            }
        }
    }
    #[test]
    fn report_names_and_existing_files() {
        let tmp = tempfile::tempdir().unwrap();
        let d = tmp.path();
        fs::write(d.join("test.json"), "old").unwrap();
        for invalid in ["", "../test", "test", "test.json", "a/b", "C:\\out"] {
            assert!(report_path(d, invalid).is_err());
        }
        assert_eq!(report_path(d, "Donanım").unwrap(), d.join("Donanım.json"));
        fs::create_dir(d.join("Örnek")).unwrap();
        assert_eq!(list(d, Mode::Folder).unwrap().len(), 1);
        let entries = list(d, Mode::Report).unwrap();
        assert_eq!(entries.len(), 2);
        assert!(entries[0].folder);
    }
}
