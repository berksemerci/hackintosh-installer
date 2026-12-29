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
mod maintenance;
mod media_ui;
mod picker;
use crate::advisor::items;
use controls::{Glyph, button, field_box};
use picker::{Choice, Mode, Picker};

const BG: C = C::from_rgb(244, 246, 251);
const PANEL: C = C::WHITE;
const LINE: C = C::from_rgb(222, 226, 238);
const TEXT: C = C::from_rgb(26, 30, 54);
const MUTED: C = C::from_rgb(86, 98, 124);
const MINT: C = C::from_rgb(85, 69, 211);
const BLUE: C = C::from_rgb(65, 100, 201);
const GOLD: C = C::from_rgb(155, 87, 4);
const RED: C = C::from_rgb(190, 42, 64);
const GREEN: C = C::from_rgb(4, 121, 94);
const PAGES: [&str; 8] = [
    "Genel bakış",
    "Donanım",
    "macOS seçimi",
    "Uyumluluk",
    "EFI hazırlığı",
    "Kurulum rehberi",
    "Recovery / USB",
    "EFI bakımı",
];
pub fn run() -> Result<()> {
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../assets/logo.png"))?;
    let logo = egui::ColorImage::from_rgba_unmultiplied(
        [icon.width as usize, icon.height as usize],
        &icon.rgba,
    );
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_icon(icon)
            .with_app_id("hackintosh-installer")
            .with_inner_size([1200., 820.])
            .with_min_inner_size([850., 560.]),
        ..Default::default()
    };
    eframe::run_native(
        concat!("Hackintosh Installer ", env!("CARGO_PKG_VERSION")),
        opts,
        Box::new(|cc| {
            style(&cc.egui_ctx);
            let mut wizard = Wizard {
                logo: Some(cc.egui_ctx.load_texture("logo", logo, Default::default())),
                ..Default::default()
            };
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
    ctx.set_visuals(egui::Visuals::light());
    ctx.style_mut(|s| {
        s.text_styles
            .insert(egui::TextStyle::Body, egui::FontId::proportional(15.));
        s.text_styles.insert(egui::TextStyle::Button, medium(14.));
        s.spacing.item_spacing = vec2(12., 10.);
        s.spacing.button_padding = vec2(14., 9.);
        s.visuals.override_text_color = Some(TEXT);
        s.visuals.selection.bg_fill = C::from_rgb(198, 195, 252);
        s.visuals.widgets.inactive.bg_fill = LINE;
        s.visuals.widgets.inactive.weak_bg_fill = LINE;
        s.visuals.extreme_bg_color = BG;
        s.visuals.window_fill = PANEL;
    });
}
enum Event {
    Progress(String),
    Scanned(Value),
    Media(String),
    Maintained(String),
    Volumes(Vec<crate::efi::Volume>),
    Drives(Vec<PathBuf>),
    Disks(Vec<crate::media::format::Disk>),
    Done(PathBuf),
    Error(String),
}
struct Wizard {
    logo: Option<egui::TextureHandle>,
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
    page: usize,
    done: [bool; 7],
    guide_step: usize,
    guide_save: bool,
    filter: String,
    saved: String,
    picker: Option<Picker>,
    media: media_ui::Media,
    maintenance: maintenance::Maintenance,
}
impl Default for Wizard {
    fn default() -> Self {
        Self {
            logo: None,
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
            page: 0,
            done: [false; 7],
            guide_step: 0,
            guide_save: false,
            filter: String::new(),
            saved: String::new(),
            picker: None,
            media: Default::default(),
            maintenance: Default::default(),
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
        "candidate" => ("Aday", GREEN),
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
                    self.media = media_ui::Media::default();
                    self.media.root = dir.display().to_string();
                    self.output = dir;
                    self.step = 4;
                }
                Event::Media(s) => self.media.result = s,
                Event::Maintained(s) => self.maintenance.result = s,
                Event::Volumes(list) => {
                    if list.is_empty() {
                        self.error="FAT32 USB veya sistem EFI bölümü bulunamadı. Bölüm bağlantısını ve izinleri denetleyin.".into();
                    }
                    self.maintenance.list = list;
                }
                Event::Drives(list) => self.media.set_drives(list),
                Event::Disks(list) => self.media.set_disks(list),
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
        if self.plan["target_macos"] != t.label() {
            self.done = [false; 7];
        }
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
            _ => {
                *self = Self {
                    logo: self.logo.take(),
                    ..Default::default()
                }
            }
        }
        Ok(())
    }
    #[cfg(test)]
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
                            C::from_rgb(235, 233, 255)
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
            Choice::Cancel => {
                self.guide_save = false;
                self.media.browsing = false;
            }
            Choice::Picked(Mode::Folder, path) => {
                if self.media.browsing {
                    self.media = media_ui::Media::default();
                    self.media.root = path.display().to_string();
                    return;
                }
                if self.guide_save {
                    use std::io::Write;
                    let dest = path.join("Kurulum-Rehberi.txt");
                    match std::fs::File::create_new(&dest).and_then(|mut f| {
                        f.write_all(crate::guide::document(&self.plan, &self.done).as_bytes())
                    }) {
                        Ok(()) => {
                            self.saved = "Rehber kaydedildi".into();
                            self.error.clear();
                        }
                        Err(e) => self.error = e.to_string(),
                    }
                    self.guide_save = false;
                    return;
                }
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

    fn navigate(&mut self, page: usize) {
        if self.worker.is_some() {
            return;
        }
        if page == 4 && (self.version.is_empty() || Version::parse(&self.version).is_err()) {
            self.page = 2;
            self.error = "EFI hazırlığı için geçerli bir macOS hedefi seçin.".into();
            return;
        }
        if self.page == 2 && !self.version.is_empty() && Version::parse(&self.version).is_err() {
            self.error = "Özel sürümü düzeltin veya alanı temizleyin.".into();
            return;
        }
        if page == 2 && self.step == 4 {
            self.step = 1;
            self.approved = false;
        }
        if page == 6 && self.page != page {
            self.media.reset_target();
        }
        if self.page != page && page == 7 {
            self.maintenance = Default::default();
        }
        self.page = page;
        self.error.clear();
        if self.step > 0 && self.step != 4 {
            self.step = match page {
                3 => 2,
                4 => 3,
                _ => 1,
            };
        }
    }

    fn dashboard(&mut self, ui: &mut Ui) {
        let a = &self.plan["advice"];
        let best = field(&a["recommended"]);
        let versions = items(&a["versions"]);
        let suggested = versions.iter().find(|r| r["version"] == best);
        let count = items(&a["findings"])
            .iter()
            .filter(|v| v["level"] == "block")
            .count();
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 191.), egui::Sense::hover());
        let p = ui.painter_at(r);
        p.rect_filled(r, 19, C::from_rgb(46, 40, 122));
        for i in (0..32).rev() {
            p.circle_filled(
                r.right_center() - vec2(r.width() * 0.20, 0.),
                90. + i as f32 * 9.,
                C::from_rgb(46 + (32 - i) * 2, 40 + (32 - i) * 2, 122 + (32 - i) * 3),
            );
        }
        if r.width() > 675. {
            art::board(&p, r.right_center() - vec2(r.width() * 0.205, 0.));
        }
        let w = if r.width() > 675. {
            r.width() * 0.58
        } else {
            r.width() - 52.
        };
        let heading = if let Some(os) = suggested {
            format!("macOS {}  {}", text(&os["name"]), best)
        } else if count > 0 {
            "Kurulum engeli var".into()
        } else {
            "Kontrol gerekiyor".into()
        };
        let tag = if suggested.is_some() {
            "ÖNERİLEN SÜRÜM"
        } else {
            "UYUMLULUK RAPORU"
        };
        p.text(
            r.min + vec2(26., 24.),
            egui::Align2::LEFT_TOP,
            tag,
            bold(12.),
            C::from_rgb(194, 196, 255),
        );
        p.text(
            r.min + vec2(25., 47.),
            egui::Align2::LEFT_TOP,
            heading,
            bold(if w > 420. { 30. } else { 23. }),
            C::WHITE,
        );
        let reason = suggested.map_or(field(&a["reason"]), |v| field(&v["reason"]));
        let g = p.layout(
            reason.into(),
            egui::FontId::proportional(14.),
            C::from_rgb(226, 227, 255),
            w,
        );
        p.galley(r.min + vec2(26., 92.), g, C::WHITE);
        let link = egui::Rect::from_min_size(r.min + vec2(25., 134.), vec2(203., 38.));
        let res = ui
            .interact(link, ui.id().with("primary"), egui::Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        p.rect_filled(link, 10, if res.hovered() { LINE } else { C::WHITE });
        p.text(
            link.left_center() + vec2(14., 0.),
            egui::Align2::LEFT_CENTER,
            if count > 0 {
                "Çözümleri incele"
            } else {
                "Uyumluluğu incele"
            },
            bold(14.),
            MINT,
        );
        controls::glyph(&p, link.right_center() - vec2(21., 0.), Glyph::Next, MINT);
        let mut next = res.clicked().then_some(3);
        ui.add_space(4.);
        ui.columns(3, |cols| {
            for (i, (name, n, kind, color, page)) in [
                ("PCI aygıtı", items(&self.hw["pci"]).len(), "CPU", MINT, 1),
                (
                    "Sürüm adayı",
                    versions
                        .iter()
                        .filter(|v| matches!(field(&v["status"]), "candidate" | "conditional"))
                        .count(),
                    "GPU",
                    GREEN,
                    2,
                ),
                (
                    "EFI paketi",
                    self.plan["packages"].as_object().map_or(0, |p| p.len()),
                    "SSD",
                    BLUE,
                    4,
                ),
            ]
            .iter()
            .enumerate()
            {
                let ui = &mut cols[i];
                let (rect, resp) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 85.), egui::Sense::click());
                let paint = ui.painter();
                paint.rect_filled(rect, 14, C::WHITE);
                paint.rect_stroke(
                    rect,
                    14,
                    Stroke::new(
                        1_f32,
                        if resp.hovered() || resp.has_focus() {
                            *color
                        } else {
                            LINE
                        },
                    ),
                    egui::StrokeKind::Inside,
                );
                let c = rect.left_center() + vec2(34., 0.);
                paint.circle_filled(c, 21., color.gamma_multiply(0.10));
                art::icon(paint, c, kind, *color);
                paint.text(
                    c + vec2(34., -11.),
                    egui::Align2::LEFT_CENTER,
                    n,
                    bold(23.),
                    TEXT,
                );
                paint.text(
                    c + vec2(34., 14.),
                    egui::Align2::LEFT_CENTER,
                    name,
                    medium(13.),
                    MUTED,
                );
                if resp
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .clicked()
                {
                    next = Some(*page);
                }
            }
        });
        ui.add_space(5.);
        ui.columns(2, |cols| {
            card(&mut cols[0], |ui| {
                title(ui, "Bu bilgisayar");
                ui.separator();
                detail(
                    ui,
                    "CPU",
                    &text(&self.hw["cpu"]).replace("(R)", "").replace("(TM)", ""),
                    "İşlemci",
                    MINT,
                );
                detail(ui, "MB", text(&self.hw["board"]), "Anakart", BLUE);
                for gpu in items(&self.plan["graphics"]).iter().take(2) {
                    detail(
                        ui,
                        "GPU",
                        gpu["name"].as_str().unwrap_or(text(&gpu["id"])),
                        text(&gpu["id"]),
                        label(field(&gpu["status"])).1,
                    );
                }
                if button(ui, "Tüm donanım", Glyph::Next, false).clicked() {
                    next = Some(1);
                }
            });
            card(&mut cols[1], |ui| {
                title(ui, "Sıradaki adımlar");
                ui.separator();
                for (i, (name, desc, page)) in [
                    ("Hedef sürümü seçin", "9 macOS sürümünü karşılaştırın.", 2),
                    (
                        "Engelleri kontrol edin",
                        "Donanıma özel çözümleri okuyun.",
                        3,
                    ),
                    (
                        "Kurulum rehberini açın",
                        "USB hazırlığından ilk açılışa kadar.",
                        5,
                    ),
                ]
                .iter()
                .enumerate()
                {
                    let (rect, res) = ui
                        .allocate_exact_size(vec2(ui.available_width(), 59.), egui::Sense::click());
                    let p = ui.painter_at(rect);
                    if res.hovered() || res.has_focus() {
                        p.rect_filled(rect, 10, BG);
                    }
                    let c = rect.left_center() + vec2(16., 0.);
                    p.circle_filled(c, 15., C::from_rgb(235, 232, 255));
                    p.text(c, egui::Align2::CENTER_CENTER, i + 1, bold(13.), MINT);
                    p.text(
                        c + vec2(25., -10.),
                        egui::Align2::LEFT_CENTER,
                        name,
                        bold(14.),
                        TEXT,
                    );
                    p.text(
                        c + vec2(25., 11.),
                        egui::Align2::LEFT_CENTER,
                        desc,
                        egui::FontId::proportional(12.),
                        MUTED,
                    );
                    if rect.width() > 305. {
                        controls::glyph(
                            &p,
                            rect.right_center() - vec2(12., 0.),
                            Glyph::Next,
                            MUTED,
                        );
                    }
                    if res
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .clicked()
                    {
                        next = Some(*page);
                    }
                }
            });
        });
        if let Some(page) = next {
            self.navigate(page);
        }
    }
    fn guide(&mut self, ui: &mut Ui) {
        let n = self.done.iter().filter(|v| **v).count();
        let bad = matches!(field(&self.plan["advice"]["status"]), "unknown" | "blocked");
        if bad {
            card(ui, |ui| {
                pill(ui, "Önce uyumluluğu kontrol edin", RED);
                ui.label(text(&self.plan["advice"]["reason"]));
                if button(ui, "Çözüm önerileri", Glyph::Next, false).clicked() {
                    self.navigate(3);
                }
            });
        }
        card(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                title(ui, &format!("{n} / 7 adım tamamlandı"));
                if button(ui, "Rehberi kaydet", Glyph::Save, false).clicked() {
                    self.guide_save = true;
                    let mut picker = Picker::new(ui.ctx(), Mode::Folder, &self.folder);
                    picker.guide = true;
                    self.picker = Some(picker);
                }
            });
            ui.add(
                egui::ProgressBar::new(n as f32 / 7.)
                    .fill(MINT)
                    .desired_height(6.),
            );
            hint(
                ui,
                "İşaretler bu oturumda tutulur. Yeniden başlatmadan önce kaydedin.",
            );
        });
        for (i, (head, body, url)) in crate::guide::STEPS.iter().enumerate() {
            card(ui, |ui| {
                ui.horizontal(|ui| {
                    pill(
                        ui,
                        &format!("0{}", i + 1),
                        if self.done[i] { GREEN } else { MINT },
                    );
                    if ui
                        .add(egui::Button::new(RichText::new(*head).font(bold(15.))).frame(false))
                        .clicked()
                    {
                        self.guide_step = i;
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if self.done[i] {
                            pill(ui, "Tamam", GREEN);
                        }
                        if self.guide_step != i && button(ui, "", Glyph::Next, false).clicked() {
                            self.guide_step = i;
                        }
                    });
                });
                if self.guide_step == i {
                    ui.label(*body);
                    if i == 0 {
                        for f in items(&self.plan["advice"]["findings"])
                            .iter()
                            .filter(|v| v["level"] == "block")
                        {
                            hint(
                                ui,
                                &format!("{} • {}", text(&f["part"]), text(&f["action"])),
                            );
                        }
                    }
                    if i == 3 {
                        hint(
                            ui,
                            if cfg!(windows) {
                                "Windows • Disk Yönetimi üzerinden USB’nin modelini ve kapasitesini doğrulayın."
                            } else {
                                "Linux • Diskler uygulamasında USB’nin modelini ve kapasitesini doğrulayın."
                            },
                        );
                    }
                    if i == 4 {
                        ui.monospace("USB/EFI/BOOT/BOOTx64.efi\nUSB/EFI/OC/config.plist\nUSB/com.apple.recovery.boot/");
                    }
                    ui.hyperlink_to("Dortania kılavuzunu aç", *url);
                    controls::confirm(ui, &mut self.done[i], "Bu adımı tamamladım");
                    if i < 6 && button(ui, "Sonraki adım", Glyph::Next, true).clicked() {
                        self.guide_step += 1;
                    }
                }
            });
        }
    }
    fn render(&mut self, ctx: &Context) {
        self.poll();
        let busy = self.worker.is_some();
        let rail = if ctx.screen_rect().width() < 990. {
            185.
        } else {
            222.
        };
        egui::SidePanel::left("rail")
            .exact_width(rail)
            .resizable(false)
            .frame(Frame::new().fill(PANEL).inner_margin(14))
            .show(ctx, |ui| {
                ui.add_space(13.);
                ui.horizontal(|ui| {
                    if let Some(logo) = &self.logo {
                        ui.image((logo.id(), vec2(38., 38.)));
                    }
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 1.;
                        ui.label(RichText::new("Hackintosh").font(bold(18.)));
                        hint(ui, concat!("Installer  ", env!("CARGO_PKG_VERSION")));
                    });
                });
                ui.add_space(24.);
                for (i, name) in PAGES.iter().enumerate() {
                    if i == 5 {
                        ui.separator();
                    }
                    let (r, res) = ui.allocate_exact_size(
                        vec2(
                            ui.available_width(),
                            if ui.max_rect().height() < 640. {
                                34.
                            } else {
                                45.
                            },
                        ),
                        egui::Sense::click(),
                    );
                    let p = ui.painter();
                    let active = self.page == i;
                    if active || res.hovered() || res.has_focus() {
                        p.rect_filled(
                            r,
                            10,
                            if active {
                                C::from_rgb(237, 234, 255)
                            } else {
                                BG
                            },
                        );
                    }
                    let color = if active { MINT } else { MUTED };
                    controls::glyph(
                        p,
                        r.left_center() + vec2(20., 0.),
                        [
                            Glyph::Home,
                            Glyph::Disk,
                            Glyph::Version,
                            Glyph::Check,
                            Glyph::Folder,
                            Glyph::Search,
                            Glyph::Save,
                            Glyph::Refresh,
                        ][i],
                        color,
                    );
                    p.text(
                        r.left_center() + vec2(39., 0.),
                        egui::Align2::LEFT_CENTER,
                        name,
                        medium(14.),
                        color,
                    );
                    if res
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .clicked()
                        && (self.step > 0 || i >= 5)
                    {
                        self.navigate(i);
                    }
                }
                ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
                    hint(
                        ui,
                        if cfg!(windows) {
                            "Windows   /   x86_64"
                        } else {
                            "Linux   /   x86_64"
                        },
                    );
                    ui.separator();
                    if !busy && button(ui, "Yeniden tara", Glyph::Refresh, false).clicked() {
                        *self = Self {
                            logo: self.logo.take(),
                            ..Default::default()
                        };
                        let _ = self.advance(ctx);
                    }
                });
            });
        egui::CentralPanel::default().frame(Frame::new().fill(BG).inner_margin(22)).show(ctx,|ui|{
            ui.horizontal(|ui|{
                ui.label(RichText::new(PAGES[self.page]).font(bold(26.)));
                ui.with_layout(Layout::right_to_left(Align::Center),|ui|{
                    if self.step>0&&!busy&&(self.version.is_empty()||Version::parse(&self.version).is_ok())&&button(ui,"Raporu kaydet",Glyph::Save,false).clicked(){
                        self.picker=Some(Picker::new(ctx,Mode::Report,&self.folder));
                    }
                    if !self.version.is_empty()&&ui.available_width()>148.{pill(ui,&format!("macOS {}",self.version),MINT);}
                });
            });
            if !self.error.is_empty(){ui.colored_label(RED,&self.error);}
            if !self.saved.is_empty(){ui.colored_label(GREEN,&self.saved);}
            if busy{ui.horizontal(|ui|{ui.spinner();ui.label(&self.status);});}
            if self.step==0&&self.page<5{return}
            ui.add_space(5.);
            egui::ScrollArea::vertical().id_salt(("content",self.page,self.step)).auto_shrink([false,false]).show(ui,|ui|{
                ui.add_enabled_ui(!busy,|ui|match self.page{
                    0=>self.dashboard(ui),
                    1=>self.hardware(ui),
                    2=>{
                        self.versions(ui);
                        hint(ui,field(&self.plan["advice"]["reason"]));
                        if button(ui,"Uyumluluğu incele",Glyph::Next,true).clicked(){self.navigate(3);}
                    }
                    3=>{
                        if button(ui,if self.version.is_empty(){"Hedef sürüm seç"}else{"EFI hazırlığına geç"},Glyph::Next,true).clicked(){self.navigate(if self.version.is_empty(){2}else{4});}
                        self.review(ui)
                    }
                    4 if self.step==4=>{
                        card(ui,|ui|{
                            title(ui,"EFI taslağı doğrulandı");
                            hint(ui,&self.output.display().to_string());
                            ui.label("Kurulum-Rehberi.txt dosyasını açın. Önyükleme öncesinde kalan kontrolleri tamamlayın.");
                            if button(ui,"Klasörü aç",Glyph::Folder,false).clicked(){
                                let cmd=if cfg!(windows){"explorer.exe"}else{"xdg-open"};
                                if let Err(e)=crate::command(cmd).arg(&self.output).spawn(){self.error=e.to_string();}
                            }
                            if button(ui,"Recovery ve USB",Glyph::Save,true).clicked(){self.navigate(6);}
                            if button(ui,"Kurulum rehberi",Glyph::Next,false).clicked(){self.navigate(5);}
                        });
                    }
                    4=>{
                        self.prepare_ui(ui);
                        let ready=self.approved&&destination(&self.folder).is_ok();
                        if ui.add_enabled_ui(ready,|ui|button(ui,"EFI taslağı oluştur",Glyph::Next,true)).inner.clicked()&&let Err(e)=self.advance(ctx){self.error=e.to_string();}
                    }
                    6=>self.media_ui(ui),
                    7=>self.maintenance_ui(ui),
                    _=>self.guide(ui)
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
    fn navigation_enforces_target_and_resets_checklist() {
        let mut app = scanned();
        app.navigate(4);
        assert_eq!(app.page, 2);
        app.choose("13.0").unwrap();
        app.navigate(4);
        assert_eq!(app.step, 3);
        app.navigate(5);
        app.done[0] = true;
        app.choose("14.0").unwrap();
        assert!(!app.done[0]);
    }
    #[test]
    fn render_each_step_without_a_display() {
        let ctx = Context::default();
        style(&ctx);
        let mut app = scanned();
        app.version = "13.0".into();
        app.advance(&ctx).unwrap();
        for size in [vec2(850., 560.), vec2(1200., 820.)] {
            for page in 0..PAGES.len() {
                app.page = page;
                let step = 1;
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
