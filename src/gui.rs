// SPDX-License-Identifier: GPL-3.0-only
use crate::{Result, Value, graphics::Version};
use eframe::egui::{self, Align, Color32 as C, Context, Frame, Layout, RichText, Stroke, Ui, vec2};
use std::{
    path::{Path, PathBuf},
    sync::mpsc::{self, Receiver, Sender},
    thread,
};

mod art;
mod controls;
mod picker;
use crate::advisor::items;
use controls::{Glyph, button, field_box};
use picker::{Choice, Mode, Picker};

const BG: C = C::from_rgb(13, 18, 27);
const PANEL: C = C::from_rgb(23, 30, 43);
const LINE: C = C::from_rgb(44, 56, 75);
const TEXT: C = C::from_rgb(239, 244, 252);
const MUTED: C = C::from_rgb(161, 178, 202);
const MINT: C = C::from_rgb(101, 229, 196);
const BLUE: C = C::from_rgb(132, 182, 255);
const GOLD: C = C::from_rgb(255, 201, 118);
const RED: C = C::from_rgb(255, 143, 148);
const STEPS: [&str; 4] = ["Donanım", "Uyumluluk", "EFI planı", "Sonuç"];

pub fn run() -> Result<()> {
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1152., 806.])
            .with_min_inner_size([750., 520.]),
        ..Default::default()
    };
    eframe::run_native(
        "Hackintosh Installer",
        opts,
        Box::new(|cc| {
            style(&cc.egui_ctx);
            let mut wizard = Wizard::default();
            wizard.advance(&cc.egui_ctx).expect("initial scan");
            Ok(Box::new(wizard))
        }),
    )?;
    Ok(())
}

fn medium(size: f32) -> egui::FontId {
    egui::FontId::new(size, egui::FontFamily::Name("medium".into()))
}
fn bold(size: f32) -> egui::FontId {
    egui::FontId::new(size, egui::FontFamily::Name("semibold".into()))
}
fn style(ctx: &Context) {
    let mut fonts = egui::FontDefinitions::default();
    for (name, bytes, family) in [
        (
            "regular",
            include_bytes!("../assets/fonts/Inter-Regular.ttf").as_slice(),
            egui::FontFamily::Proportional,
        ),
        (
            "medium",
            include_bytes!("../assets/fonts/Inter-Medium.ttf").as_slice(),
            medium(15.).family,
        ),
        (
            "semibold",
            include_bytes!("../assets/fonts/Inter-SemiBold.ttf").as_slice(),
            bold(15.).family,
        ),
    ] {
        fonts
            .font_data
            .insert(name.into(), egui::FontData::from_static(bytes).into());
        let mut names = fonts.families[&egui::FontFamily::Proportional].clone();
        names.insert(0, name.into());
        fonts.families.insert(family, names);
    }
    ctx.set_fonts(fonts);
    ctx.set_visuals(egui::Visuals::dark());
    ctx.style_mut(|s| {
        s.text_styles
            .insert(egui::TextStyle::Body, egui::FontId::proportional(15.));
        s.text_styles.insert(egui::TextStyle::Button, medium(14.));
        s.spacing.item_spacing = vec2(12., 10.);
        s.spacing.button_padding = vec2(14., 9.);
        s.visuals.override_text_color = Some(TEXT);
        s.visuals.selection.bg_fill = C::from_rgb(21, 104, 97);
        s.visuals.widgets.inactive.bg_fill = LINE;
        s.visuals.widgets.inactive.weak_bg_fill = LINE;
        s.visuals.extreme_bg_color = BG;
        s.visuals.window_fill = PANEL;
    });
}
enum Event {
    Progress(String),
    Scanned(Value),
    Done(PathBuf),
    Error(String),
}
struct Wizard {
    step: usize,
    version: String,
    hw: Value,
    plan: Value,
    folder: String,
    approved: bool,
    worker: Option<Receiver<Event>>,
    status: String,
    error: String,
    output: PathBuf,
    texture: Option<egui::TextureHandle>,
    filter: String,
    saved: String,
    picker: Option<Picker>,
}
impl Default for Wizard {
    fn default() -> Self {
        Self {
            step: 0,
            version: String::new(),
            hw: Value::Null,
            plan: Value::Null,
            folder: String::new(),
            approved: false,
            worker: None,
            status: String::new(),
            error: String::new(),
            output: PathBuf::new(),
            texture: None,
            filter: String::new(),
            saved: String::new(),
            picker: None,
        }
    }
}

fn destination(folder: &str) -> Result<PathBuf> {
    let parent = Path::new(folder.trim());
    if !parent.is_absolute() || !parent.is_dir() {
        return Err("Mevcut bir ana klasör seçin.".into());
    }
    for i in 1..=999 {
        let path = parent.join(if i == 1 {
            "EFI-draft".to_string()
        } else {
            format!("EFI-draft-{i}")
        });
        if !path.try_exists()? {
            return Ok(path);
        }
    }
    Err("Yeni bir çıktı klasörü seçin.".into())
}

fn card(ui: &mut Ui, body: impl FnOnce(&mut Ui)) {
    Frame::new()
        .fill(PANEL)
        .stroke(Stroke::new(1_f32, LINE))
        .corner_radius(13)
        .inner_margin(17)
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            body(ui);
        });
}
fn text(v: &Value) -> &str {
    v.as_str()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or("Belirlenemedi")
}
fn hint(ui: &mut Ui, s: &str) {
    ui.label(RichText::new(s).size(14.).color(MUTED));
}
fn title(ui: &mut Ui, s: &str) {
    ui.label(RichText::new(s).font(bold(18.)).color(TEXT));
}
fn pill(ui: &mut Ui, s: &str, c: C) {
    Frame::new()
        .fill(c.gamma_multiply(0.12))
        .corner_radius(7)
        .inner_margin(egui::Margin::symmetric(9, 4))
        .show(ui, |ui| {
            ui.label(RichText::new(s).font(medium(12.5)).color(c));
        });
}
fn row(ui: &mut Ui, k: &str, v: &str) {
    ui.horizontal_top(|ui| {
        ui.allocate_ui_with_layout(vec2(164., 18.), Layout::top_down(Align::Min), |ui| {
            ui.set_min_width(164.);
            hint(ui, k)
        });
        ui.label(v);
    });
}
fn label(status: &str) -> (&'static str, C) {
    match status {
        "blocked" | "unsupported" => ("Engel", RED),
        "risk" => ("Risk", RED),
        "conditional" => ("Koşullu", GOLD),
        "candidate" => ("Aday", MINT),
        "below_minimum" | "above_maximum" => ("Sürüm sınırı", RED),
        "patch_required" => ("Yama gerekli", GOLD),
        "review" => ("İnceleyin", GOLD),
        _ => ("Belirsiz", MUTED),
    }
}
fn bytes(v: &Value, divisor: f64, unit: &str) -> String {
    v.as_f64()
        .map_or_else(|| "".into(), |n| format!("{:.1} {unit}", n / divisor))
}
fn join(parts: &[&str]) -> String {
    parts
        .iter()
        .copied()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("  ·  ")
}
fn field(v: &Value) -> &str {
    v.as_str().unwrap_or_default()
}
fn detail(ui: &mut Ui, icon: &str, name: &str, sub: &str, tint: C) {
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(vec2(36., 36.), egui::Sense::hover());
        ui.painter().rect_filled(r, 9, tint.gamma_multiply(0.11));
        art::icon(ui.painter(), r.center(), icon, tint);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 3.;
            ui.label(RichText::new(name).font(medium(15.)).color(TEXT));
            hint(ui, sub);
        });
    });
}
impl Wizard {
    fn start(
        &mut self,
        ctx: &Context,
        status: &str,
        job: impl FnOnce(&Sender<Event>, &Context) -> Result<Event> + Send + 'static,
    ) {
        let (tx, rx) = mpsc::channel();
        self.worker = Some(rx);
        self.status = status.into();
        let ctx = ctx.clone();
        thread::spawn(move || {
            let event = job(&tx, &ctx).unwrap_or_else(|e| Event::Error(e.to_string()));
            let _ = tx.send(event);
            ctx.request_repaint();
        });
    }
    fn poll(&mut self) {
        while let Some(rx) = &self.worker {
            let msg = match rx.try_recv() {
                Ok(e) => e,
                Err(mpsc::TryRecvError::Empty) => break,
                Err(_) => Event::Error("İşlem beklenmedik biçimde durdu.".into()),
            };
            match msg {
                Event::Progress(s) => {
                    self.status = s;
                    continue;
                }
                Event::Scanned(hw) => {
                    if let Err(e) = self.load_scan(hw) {
                        self.error = e.to_string();
                    }
                }
                Event::Done(dir) => {
                    if let Ok(bytes) = std::fs::read(dir.join("report.json"))
                        && let Ok(report) = serde_json::from_slice(&bytes)
                    {
                        self.plan = report;
                    }
                    self.output = dir;
                    self.step = 4;
                }
                Event::Error(e) => self.error = e,
            }
            self.worker = None;
        }
    }
    fn load_scan(&mut self, hw: Value) -> Result<()> {
        let base = crate::evaluate(&hw, None)?;
        self.version = field(&base["advice"]["recommended"]).to_owned();
        self.plan = if self.version.is_empty() {
            base
        } else {
            crate::evaluate(&hw, Some(Version::parse(&self.version)?))?
        };
        self.hw = hw;
        self.step = 1;
        self.approved = false;
        self.saved.clear();
        Ok(())
    }
    fn choose(&mut self, v: &str) -> Result<()> {
        let t = Version::parse(v.trim())?;
        self.plan = crate::evaluate(&self.hw, Some(t))?;
        self.version = v.trim().into();
        self.approved = false;
        self.error.clear();
        self.saved.clear();
        Ok(())
    }
    fn advance(&mut self, ctx: &Context) -> Result<()> {
        if self.worker.is_some() {
            return Ok(());
        }
        self.error.clear();
        match self.step {
            0 => self.start(ctx, "Donanım taranıyor…", |_, _| {
                Ok(Event::Scanned(crate::scan()?))
            }),
            1 => {
                if !self.version.is_empty() {
                    self.choose(&self.version.clone())?;
                }
                self.approved = false;
                self.step = 2;
            }
            2 => {
                if self.version.is_empty() {
                    return Err("Donanım ekranından bir hedef sürüm seçin.".into());
                }
                self.choose(&self.version.clone())?;
                self.step = 3;
            }
            3 => {
                if !self.approved {
                    return Err("Taslak uyarısını onaylayın.".into());
                }
                let root = destination(&self.folder)?;
                let plan = self.plan.clone();
                self.start(ctx, "Hazırlanıyor…", move |tx, ctx| {
                    crate::package::prepare_with(&plan, &root, |msg| {
                        let _ = tx.send(Event::Progress(msg.into()));
                        ctx.request_repaint();
                    })
                    .map_err(|e| format!("{e}  •  {}", root.display()))?;
                    Ok(Event::Done(root.join("draft")))
                });
            }
            _ => *self = Self::default(),
        }
        Ok(())
    }
    fn back(&mut self) {
        if self.worker.is_none() && (1..=3).contains(&self.step) {
            self.step -= 1;
            self.error.clear();
            self.approved = false;
        }
    }

    fn hardware(&mut self, ui: &mut Ui) {
        let hw = &self.hw;
        let plan = &self.plan;
        let c = &plan["compatibility"];
        let pci = items(&hw["pci"]);
        card(ui, |ui| {
            ui.horizontal(|ui| {
                title(ui, "Donanım envanteri");
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    pill(ui, &format!("{} PCI aygıtı", pci.len()), BLUE)
                });
            });
            ui.separator();
            let cpu = text(&hw["cpu"]).replace("(R)", "").replace("(TM)", "");
            let cores = hw["cores"]
                .as_u64()
                .map(|v| format!("{v} çekirdek"))
                .unwrap_or_default();
            let threads = hw["threads"]
                .as_u64()
                .map(|v| format!("{v} iş parçacığı"))
                .unwrap_or_default();
            let (state, col) = label(field(&c["cpu"]["status"]));
            detail(ui, "CPU", &cpu, &join(&[&cores, &threads, state]), col);
            let board = &hw["board"];
            let bios = hw["bios"]
                .as_str()
                .map(|v| format!("BIOS {v}"))
                .unwrap_or_default();
            detail(
                ui,
                "MB",
                text(board),
                &join(&[
                    field(&hw["board_vendor"]),
                    field(&c["motherboard"]["chipset_hint"]),
                    &bios,
                ]),
                BLUE,
            );
            let ram = bytes(&hw["memory_bytes"], 1073741824., "GiB");
            if !ram.is_empty() {
                detail(
                    ui,
                    "RAM",
                    &format!("{ram} bellek"),
                    if cfg!(windows) {
                        "Takılı fiziksel bellek"
                    } else {
                        "Çekirdeğin gördüğü toplam bellek"
                    },
                    BLUE,
                );
            }
            for g in items(&plan["graphics"]) {
                let (state, col) = label(field(&g["status"]));
                let name = field(&g["name"]).replace("(R)", "").replace("(TM)", "");
                let fallback = match field(&g["id"]) {
                    "1002:73ff" => "Radeon RX 6600 / XT",
                    "8086:4680" => "Intel UHD Graphics 770",
                    "10de:2d05" => "GeForce RTX 5060",
                    _ => "Grafik denetleyicisi",
                };
                detail(
                    ui,
                    "GPU",
                    if name.is_empty() { fallback } else { &name },
                    &join(&[field(&g["id"]), state]),
                    col,
                );
            }
            for key in ["ethernet", "wifi"] {
                for d in items(&c[key]) {
                    let name = pci
                        .iter()
                        .find(|v| v["id"] == d["id"])
                        .and_then(|v| v["name"].as_str())
                        .unwrap_or(text(&d["model"]));
                    detail(
                        ui,
                        if key == "ethernet" { "LAN" } else { "NET" },
                        name,
                        &join(&[
                            field(&d["id"]),
                            d["kext"].as_str().unwrap_or("Elle doğrulanmalı"),
                        ]),
                        label(field(&d["status"])).1,
                    );
                }
            }
            for (i, d) in items(&c["storage"]["disks"]).iter().enumerate() {
                let info = &hw["disk_details"][i];
                let firmware = info["firmware"]
                    .as_str()
                    .map(|v| format!("FW {v}"))
                    .unwrap_or_default();
                let (state, col) = label(field(&d["status"]));
                detail(
                    ui,
                    "SSD",
                    text(&d["model"]),
                    &join(&[&bytes(&info["bytes"], 1e9, "GB"), &firmware, state]),
                    col,
                );
            }
            ui.separator();
            ui.collapsing("Tüm PCI aygıtlarını göster", |ui| {
                field_box(
                    ui,
                    &mut self.filter,
                    "Model, sınıf veya PCI kimliği ara",
                    Glyph::Search,
                    ui.available_width(),
                    false,
                );
                for d in pci {
                    let line = join(&[field(&d["id"]), field(&d["class"]), field(&d["name"])]);
                    if line.to_lowercase().contains(&self.filter.to_lowercase()) {
                        hint(ui, &line);
                    }
                }
            });
        });
    }
    fn versions(&mut self, ui: &mut Ui) {
        let mut choice = None;
        card(ui, |ui| {
            ui.horizontal(|ui| {
                title(ui, "macOS sürümleri");
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    hint(ui, "Hedef seçin")
                });
            });
            ui.separator();
            let advice = &self.plan["advice"];
            ui.spacing_mut().item_spacing.y = 5.;
            for item in items(&advice["versions"]) {
                let version = field(&item["version"]);
                let active = self.version == version;
                let (mut state, mut color) = label(field(&item["status"]));
                if advice["recommended"] == version {
                    state = "Önerilen";
                    color = MINT;
                }
                let (r, res) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 39.), egui::Sense::click());
                let p = ui.painter();
                if active || res.hovered() {
                    p.rect_filled(
                        r,
                        7,
                        if active {
                            C::from_rgb(31, 60, 68)
                        } else {
                            LINE
                        },
                    );
                }
                let center = r.left_center() + vec2(15., 0.);
                p.circle_stroke(
                    center,
                    6.5,
                    Stroke::new(1.4_f32, if active { MINT } else { MUTED }),
                );
                if active {
                    p.circle_filled(center, 3.5, MINT);
                }
                p.text(
                    center + vec2(17., 0.),
                    egui::Align2::LEFT_CENTER,
                    format!("{}   {}", field(&item["name"]), version),
                    medium(14.5),
                    TEXT,
                );
                p.text(
                    r.right_center() - vec2(10., 0.),
                    egui::Align2::RIGHT_CENTER,
                    state,
                    egui::FontId::proportional(13.5),
                    color,
                );
                if res
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .on_hover_text(field(&item["reason"]))
                    .clicked()
                {
                    choice = Some(version.to_owned());
                }
            }
            ui.separator();
            ui.horizontal(|ui| {
                hint(ui, "Özel sürüm");
                let invalid = !self.version.is_empty() && Version::parse(&self.version).is_err();
                if field_box(
                    ui,
                    &mut self.version,
                    "Örn. 14.5",
                    Glyph::Version,
                    ui.available_width(),
                    invalid,
                )
                .changed()
                {
                    self.approved = false;
                    self.saved.clear();
                    if self.version.is_empty() {
                        self.plan = crate::evaluate(&self.hw, None).unwrap_or_default();
                        self.error.clear();
                    } else {
                        choice = Some(self.version.clone());
                    }
                }
            });
            ui.add_space(5.);
            hint(ui, "Seçim, EFI taslağının hedefidir. macOS indirilmez.");
        });
        if let Some(v) = choice
            && let Err(e) = self.choose(&v)
        {
            self.error = e.to_string();
        }
    }
    fn banner(&mut self, ui: &mut Ui) {
        let texture = self.texture.get_or_insert_with(|| art::landscape(ui.ctx()));
        let advice = &self.plan["advice"];
        let best = field(&advice["recommended"]);
        let target = items(&advice["versions"])
            .iter()
            .find(|v| v["version"] == best);
        let reason = field(&advice["reason"]);
        if let Some(os) = target {
            let name = field(&os["name"]);
            art::panorama(
                ui,
                texture,
                if os["status"] == "conditional" {
                    "KOŞULLU ÖNERİ"
                } else {
                    "ÖNERİLEN HEDEF"
                },
                &format!("macOS {name}  {best}"),
                field(&os["reason"]),
                MINT,
            );
        } else if !items(&self.plan["graphics"]).is_empty()
            && items(&self.plan["graphics"])
                .iter()
                .all(|g| g["status"] == "unsupported")
        {
            art::panorama(
                ui,
                texture,
                "GRAFİK DESTEĞİ",
                "Uyumlu sürüm bulunamadı",
                "Algılanan ekran kartları macOS hızlandırmasını desteklemiyor. Çözüm seçeneklerini uyumluluk ekranında inceleyin.",
                RED,
            );
        } else {
            art::panorama(
                ui,
                texture,
                "DONANIM ANALİZİ",
                "Elle inceleme gerekiyor",
                reason,
                GOLD,
            );
        }
    }
    fn review(&self, ui: &mut Ui) {
        let p = &self.plan;
        let a = &p["advice"];
        ui.horizontal(|ui| {
            title(ui, "Uyumluluk ve çözüm önerileri");
            if !self.version.is_empty() {
                pill(ui, &format!("macOS {}", self.version), BLUE);
            }
        });
        hint(ui, field(&a["reason"]));
        for item in items(&a["findings"]) {
            let (tag, col) = match field(&item["level"]) {
                "block" => ("Engel", RED),
                "review" => ("Kontrol", GOLD),
                _ => ("Bilgi", BLUE),
            };
            card(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    pill(ui, tag, col);
                    ui.label(RichText::new(text(&item["part"])).font(bold(16.)));
                });
                hint(ui, field(&item["reason"]));
                ui.label(field(&item["action"]));
            });
        }
        card(ui, |ui| {
            title(ui, "Platform notları");
            for note in items(&p["review"]) {
                hint(ui, &format!("•  {}", text(note)));
            }
            ui.hyperlink_to(
                "Dortania donanım kılavuzu",
                "https://dortania.github.io/OpenCore-Install-Guide/macos-limits.html",
            );
        });
    }
    fn prepare_ui(&mut self, ui: &mut Ui) {
        if self.worker.is_some() {
            card(ui, |ui| {
                title(ui, "EFI hazırlanıyor");
                hint(ui, &self.status);
                hint(ui, "İşlem tamamlanana kadar bu pencereyi açık tutun.");
            });
        }
        let p = &self.plan;
        let platform = &p["platform"];
        title(ui, "EFI hazırlık planı");
        let (state, color) = label(field(&p["advice"]["status"]));
        ui.horizontal_wrapped(|ui| {
            pill(ui, state, color);
            hint(ui, field(&p["advice"]["reason"]));
        });
        card(ui, |ui| {
            title(ui, "Çıktı konumu");
            ui.horizontal(|ui| {
                let bad = !self.folder.is_empty() && !Path::new(self.folder.trim()).is_absolute();
                if field_box(
                    ui,
                    &mut self.folder,
                    "Ana klasörün tam yolu",
                    Glyph::Folder,
                    ui.available_width() - 143.,
                    bad,
                )
                .changed()
                {
                    self.approved = false;
                    self.error.clear();
                }
                if button(ui, "Klasör seç", Glyph::FolderPlus, false).clicked() {
                    self.picker = Some(Picker::new(ui.ctx(), Mode::Folder, &self.folder));
                }
            });
            if !self.folder.is_empty() && self.worker.is_none() {
                match destination(&self.folder) {
                    Ok(path) => hint(ui, &path.display().to_string()),
                    Err(e) => hint(ui, &e.to_string()),
                }
            }
            hint(
                ui,
                "Yeni bir klasör oluşturulur. USB biçimlendirilmez ve sistem EFI bölümü değiştirilmez.",
            );
            controls::confirm(
                ui,
                &mut self.approved,
                "Taslağın önyükleme öncesi elle kontrol gerektirdiğini anladım.",
            );
        });
        card(ui, |ui| {
            row(ui, "macOS", &self.version);
            row(
                ui,
                "SMBIOS",
                platform["smbios"]["model"]
                    .as_str()
                    .unwrap_or("Elle yapılandırılmalı"),
            );
            ui.separator();
            title(ui, "İndirilecek paketler");
            for (name, entry) in p["packages"].as_object().into_iter().flatten() {
                row(ui, name, text(&entry["version"]));
            }
            ui.separator();
            title(ui, "ACPI tabloları");
            if items(&platform["acpi"]).is_empty() {
                hint(ui, "Otomatik SSDT eşleşmesi yok.");
            }
            for entry in items(&platform["acpi"]) {
                row(
                    ui,
                    if entry["enabled"] == true {
                        "Etkin"
                    } else {
                        "Devre dışı"
                    },
                    text(&entry["file"]),
                );
                hint(ui, field(&entry["reason"]));
            }
        });
        hint(
            ui,
            "GitHub indirmeleri SHA-256 ile denetlenir. Üretilen config.plist kişisel kimlikler içerebilir. Dosyayı herkese açık paylaşmayın.",
        );
    }

    fn picker_ui(&mut self, ctx: &Context) {
        let Some(answer) = self.picker.as_mut().and_then(|p| p.show(ctx)) else {
            return;
        };
        self.picker = None;
        match answer {
            Choice::Cancel => (),
            Choice::Picked(Mode::Folder, path) => {
                self.folder = path.display().to_string();
                self.error.clear();
                self.approved = false;
            }
            Choice::Picked(Mode::Report, path) => {
                let result = std::fs::File::create_new(&path)
                    .map_err(|e| e.to_string())
                    .and_then(|f| {
                        serde_json::to_writer_pretty(f, &self.plan).map_err(|e| e.to_string())
                    });
                match result {
                    Ok(()) => {
                        self.saved = "Rapor kaydedildi".into();
                        self.error.clear();
                    }
                    Err(e) => self.error = e,
                }
            }
        }
        ctx.request_repaint();
    }
    fn render(&mut self, ctx: &Context) {
        self.poll();
        let busy = self.worker.is_some();
        let narrow = ctx.screen_rect().width() < 930.;
        let margin = if narrow { 16 } else { 28 };
        let border = Stroke::new(1_f32, LINE);
        egui::TopBottomPanel::top("nav")
            .frame(
                Frame::new()
                    .fill(PANEL)
                    .inner_margin(egui::Margin::symmetric(margin, 13)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(35., 37.), egui::Sense::hover());
                    art::logo(ui.painter(), r.center(), 36.);
                    ui.label(RichText::new("Hackintosh Installer").font(bold(18.)));
                    if !narrow {
                        pill(ui, env!("CARGO_PKG_VERSION"), MUTED);
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.add_enabled_ui(!busy, |ui| {
                            if self.step > 0
                                && button(ui, "Raporu kaydet", Glyph::Save, false).clicked()
                            {
                                if !self.version.is_empty()
                                    && Version::parse(&self.version).is_err()
                                {
                                    self.error = "Önce geçerli bir hedef sürüm girin.".into();
                                } else {
                                    self.picker =
                                        Some(Picker::new(ctx, Mode::Report, &self.folder));
                                }
                            }
                            if self.step > 0
                                && button(ui, "Yeniden tara", Glyph::Refresh, false).clicked()
                            {
                                *self = Self::default();
                                let _ = self.advance(ctx);
                            }
                            if !self.saved.is_empty() && !narrow {
                                hint(ui, &self.saved);
                            }
                        });
                    });
                });
            });
        egui::TopBottomPanel::bottom("footer")
            .frame(
                Frame::new()
                    .fill(PANEL)
                    .stroke(border)
                    .inner_margin(egui::Margin::symmetric(margin, 13)),
            )
            .show(ctx, |ui| {
                if !self.error.is_empty() {
                    egui::ScrollArea::vertical()
                        .id_salt("errors")
                        .max_height(62.)
                        .show(ui, |ui| {
                            ui.colored_label(RED, &self.error);
                        });
                }
                ui.horizontal(|ui| {
                    if busy {
                        ui.spinner();
                        ui.label(&self.status);
                        return;
                    }
                    if (2..=3).contains(&self.step)
                        && button(ui, "Geri", Glyph::Back, false).clicked()
                    {
                        self.back();
                    }
                    if self.step == 1 && !self.version.is_empty() {
                        pill(ui, &format!("macOS {}", self.version), BLUE);
                        if !narrow {
                            hint(ui, field(&self.plan["advice"]["reason"]));
                        }
                    } else if self.step == 1 {
                        let count = items(&self.plan["advice"]["findings"])
                            .iter()
                            .filter(|f| f["level"] == "block")
                            .count();
                        if count > 0 {
                            pill(ui, &format!("{count} engel"), RED);
                        }
                        hint(ui, "Otomatik hedef seçilmedi");
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let name = match self.step {
                            0 => "Tekrar dene",
                            1 => "Çözümleri incele",
                            2 if self.version.is_empty() => "Hedef seç",
                            2 => "EFI planına geç",
                            3 => "EFI taslağı oluştur",
                            _ => "Yeni tarama",
                        };
                        let ready =
                            self.step != 3 || (self.approved && !self.folder.trim().is_empty());
                        if ui
                            .add_enabled_ui(ready, |ui| button(ui, name, Glyph::Next, true))
                            .inner
                            .clicked()
                        {
                            if self.step == 2 && self.version.is_empty() {
                                self.back();
                            } else {
                                if self.step == 4 {
                                    *self = Self::default();
                                }
                                if let Err(e) = self.advance(ctx) {
                                    self.error = e.to_string();
                                }
                            }
                            ctx.request_repaint();
                        }
                    });
                });
            });
        egui::CentralPanel::default().frame(Frame::new().fill(BG).inner_margin(egui::Margin::symmetric(margin,12))).show(ctx,|ui|{
            ui.horizontal(|ui|{
                for (i,step) in STEPS.iter().enumerate(){
                    let active=i+1==self.step;
                    let c=if active{MINT}else{MUTED};
                    let response=ui.add(egui::Button::new(RichText::new(format!("0{}   {step}",i+1)).color(c).font(medium(14.))).fill(if active{C::from_rgb(22,51,54)}else{BG}).corner_radius(8));
                    if response.clicked()&&!busy&&self.step<=3{
                        if i+1<self.step{while i+1<self.step{self.back();}}
                        else if i==self.step && (1..=2).contains(&self.step) && let Err(e)=self.advance(ctx){self.error=e.to_string();}
                    }
                }
            });
            egui::ScrollArea::vertical().id_salt(("body",self.step)).auto_shrink([false,false]).show(ui,|ui|{
                ui.add_enabled_ui(!busy,|ui|match self.step{
                    0=>{
                        let texture=self.texture.get_or_insert_with(||art::landscape(ctx));
                        art::panorama(ui,texture,"YEREL DONANIM ANALİZİ",if busy{"Donanım taranıyor"}else{"Tarama tamamlanamadı"},"İşlemci, ekran kartı, anakart, ağ ve depolama bilgileri yerel olarak okunur.",MINT);
                        if busy{ui.add(egui::ProgressBar::new(0.6).animate(true).fill(MINT));}
                    }
                    1=>{
                        self.banner(ui);
                        if narrow{self.hardware(ui);self.versions(ui);}
                        else{ui.columns(2,|cols|{self.hardware(&mut cols[0]);self.versions(&mut cols[1]);});}
                    }
                    2=>self.review(ui),
                    3=>self.prepare_ui(ui),
                    _=>{
                        let texture=self.texture.get_or_insert_with(||art::landscape(ctx));
                        art::panorama(ui,texture,"OCVALIDATE BAŞARILI","EFI taslağı hazır","Doğrulama tamamlandı. Önyüklemeden önce ACPI, SMBIOS, USB ve platform yamalarını inceleyin.",MINT);
                        card(ui,|ui|{
                            title(ui,"Çıktı klasörü");
                            hint(ui,&self.output.display().to_string());
                            row(ui,"EFI/OC","config.plist, ACPI tabloları, kext ve UEFI dosyaları");
                            row(ui,"report.json","Donanım ve uyumluluk değerlendirmesi");
                            row(ui,"ocvalidate.log","OpenCore doğrulama günlüğü");
                            if button(ui,"Klasörü aç",Glyph::Folder,false).clicked(){
                                let cmd=if cfg!(windows){"explorer.exe"}else{"xdg-open"};
                                if let Err(e)=std::process::Command::new(cmd).arg(&self.output).spawn(){self.error=e.to_string();}
                            }
                        });
                    }
                });
            });
        });
    }
}
impl eframe::App for Wizard {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        self.render(ctx);
        self.picker_ui(ctx);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn scanned() -> Wizard {
        Wizard {
            step: 1,
            hw: json!({"cpu":"AMD Ryzen 5 5600X","board":"B550","chassis_type":3,"pci":[{"class":"0300","id":"1002:73ff"}]}),
            ..Wizard::default()
        }
    }
    #[test]
    fn scan_selects_a_real_match_only() {
        let mut app = scanned();
        let mut hw = app.hw.clone();
        app.load_scan(hw.clone()).unwrap();
        assert_eq!(app.version, "15.0");
        assert_eq!(app.plan["target_macos"], "15.0.0");
        hw["pci"][0]["id"] = json!("10de:2d05");
        app.load_scan(hw).unwrap();
        assert_eq!(app.version, "");
        assert_eq!(app.plan["advice"]["status"], "blocked");
        app.advance(&Context::default()).unwrap();
        assert_eq!(app.step, 2);
        assert!(app.advance(&Context::default()).is_err());
    }
    #[test]
    fn revisiting_target_recomputes_all_choices() {
        let ctx = Context::default();
        let mut app = scanned();
        app.version = "invalid".into();
        assert!(app.advance(&ctx).is_err());
        assert_eq!(app.step, 1);
        app.version = "12.0".into();
        app.advance(&ctx).unwrap();
        assert_eq!(app.plan["graphics"][0]["status"], "below_minimum");
        assert!(app.plan["packages"]["WhateverGreen"].is_null());
        app.advance(&ctx).unwrap();
        assert!(app.advance(&ctx).is_err());
        app.approved = true;
        app.back();
        app.back();
        assert!(!app.approved);
        app.version = "12.1".into();
        app.advance(&ctx).unwrap();
        assert!(app.plan["packages"]["WhateverGreen"].is_object());
        assert_eq!(app.plan["platform"]["smbios"]["model"], "MacPro7,1");
    }
    #[test]
    fn new_folder_never_overwrites() {
        let dir = tempfile::tempdir().unwrap();
        let base = dir.path().to_str().unwrap();
        let first = destination(base).unwrap();
        std::fs::create_dir(&first).unwrap();
        std::fs::write(first.join("keep"), b"abc").unwrap();
        assert_eq!(destination(base).unwrap(), dir.path().join("EFI-draft-2"));
        assert!(destination("").is_err());
        assert!(destination("relative").is_err());
        assert_eq!(std::fs::read(first.join("keep")).unwrap(), b"abc");
    }
    #[test]
    fn worker_error_allows_retry() {
        let (tx, rx) = mpsc::channel();
        let mut app = Wizard {
            step: 3,
            worker: Some(rx),
            ..Wizard::default()
        };
        tx.send(Event::Progress("test".into())).unwrap();
        app.poll();
        assert_eq!(app.status, "test");
        app.back();
        assert_eq!(app.step, 3);
        tx.send(Event::Error("offline".into())).unwrap();
        app.poll();
        assert_eq!(app.error, "offline");
        assert!(app.worker.is_none());
        app.back();
        assert_eq!(app.step, 2);
        assert!(app.error.is_empty());
    }
    #[test]
    fn completion_and_reset() {
        let (tx, rx) = mpsc::channel();
        let mut app = Wizard {
            step: 3,
            worker: Some(rx),
            ..scanned()
        };
        tx.send(Event::Done(PathBuf::from("result"))).unwrap();
        app.poll();
        assert_eq!(app.step, 4);
        assert_eq!(app.output, Path::new("result"));
        app.advance(&Context::default()).unwrap();
        assert_eq!(app.step, 0);
        assert!(app.hw.is_null());
    }
    #[test]
    fn render_each_step_without_a_display() {
        let ctx = Context::default();
        style(&ctx);
        let mut app = scanned();
        app.version = "13.0".into();
        app.advance(&ctx).unwrap();
        for size in [vec2(750., 520.), vec2(1152., 806.)] {
            for step in 0..5 {
                app.step = step;
                let input = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                    ..Default::default()
                };
                let output = ctx.run(input, |ctx| app.render(ctx));
                assert!(!output.shapes.is_empty());
                assert_eq!(app.step, step);
            }
        }
    }
}
