// SPDX-License-Identifier: GPL-3.0-only
use super::*;
use crate::{
    lang::{self, Preferences, pick},
    update::{self, Release},
};

#[derive(Default)]
enum State {
    #[default]
    Idle,
    Current,
    Available(Release),
    Downloading,
    Installed(String),
    Failed(String),
}
type Check = std::result::Result<Option<Release>, String>;

#[derive(Default)]
pub(super) struct Settings {
    prefs: Preferences,
    state: State,
    checking: Option<Receiver<Check>>,
    saved: bool,
    auto_pending: bool,
}
impl Settings {
    pub fn open(ctx: &Context) -> Self {
        let mut s = Self {
            prefs: Preferences {
                english: lang::english(),
                ..Preferences::load()
            },
            ..Self::default()
        };
        if s.prefs.check {
            s.check(ctx, true)
        }
        s
    }
    fn check(&mut self, ctx: &Context, automatic: bool) {
        let (tx, rx) = mpsc::channel();
        self.checking = Some(rx);
        self.auto_pending = automatic && self.prefs.install;
        self.state = State::Idle;
        let ctx = ctx.clone();
        let english = self.prefs.english;
        thread::spawn(move || {
            lang::set(english);
            let _ = tx.send(update::check().map_err(|e| e.to_string()));
            ctx.request_repaint();
        });
    }
    pub fn badge(&self) -> bool {
        matches!(self.state, State::Installed(_) | State::Available(_))
    }
    pub fn finish(&mut self, result: std::result::Result<(String, tempfile::TempPath), String>) {
        self.state = match result {
            Err(e) => State::Failed(e),
            Ok((version, path)) => match self_replace::self_replace(&path) {
                Ok(()) => State::Installed(version),
                Err(e) => State::Failed(e.to_string()),
            },
        };
    }
}
impl Wizard {
    pub(super) fn poll_updates(&mut self, ctx: &Context) {
        let s = &mut self.settings;
        if let Some(rx) = &s.checking {
            let result = match rx.try_recv() {
                Ok(r) => r,
                Err(mpsc::TryRecvError::Empty) => return,
                Err(_) => Err(pick("Denetim kesildi", "Check interrupted").into()),
            };
            s.checking = None;
            s.state = match result {
                Ok(None) => State::Current,
                Ok(Some(r)) => State::Available(r),
                Err(e) => State::Failed(e),
            };
        }
        if self.worker.is_none()
            && self.picker.is_none()
            && s.auto_pending
            && s.prefs.install
            && matches!(s.state, State::Available(_))
        {
            self.install_update(ctx);
        }
    }
    fn install_update(&mut self, ctx: &Context) {
        let State::Available(release) = &self.settings.state else {
            return;
        };
        let release = release.clone();
        self.settings.auto_pending = false;
        self.settings.state = State::Downloading;
        self.start(
            ctx,
            pick(
                "Güncelleme indiriliyor ve doğrulanıyor…",
                "Downloading and verifying the update…",
            ),
            move |_, _| {
                Ok(Event::Update(
                    release
                        .download()
                        .map(|file| (release.version.to_string(), file))
                        .map_err(|e| e.to_string()),
                ))
            },
        );
    }
    pub(super) fn settings_ui(&mut self, ui: &mut Ui) {
        let mut install = false;
        let s = &mut self.settings;
        let mut next = s.prefs;
        card(ui, |ui| {
            title(ui, "Dil / Language");
            ui.horizontal(|ui| {
                ui.selectable_value(
                    &mut next.english,
                    false,
                    RichText::new("Türkçe").font(medium(16.)),
                );
                ui.selectable_value(
                    &mut next.english,
                    true,
                    RichText::new("English").font(medium(16.)),
                );
            });
            hint(
                ui,
                pick(
                    "Arayüz, donanım önerileri ve yeni rehberler için kullanılır.",
                    "Applies to the interface, hardware advice and new guides.",
                ),
            );
        });
        card(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                title(ui, pick("Uygulama güncellemeleri", "Application updates"));
                pill(ui, concat!("v", env!("CARGO_PKG_VERSION")), MINT);
            });
            controls::confirm(
                ui,
                &mut next.check,
                pick(
                    "Açılışta GitHub Releases üzerinden denetle",
                    "Check GitHub Releases at startup",
                ),
            );
            if !next.check {
                next.install = false
            }
            ui.add_enabled_ui(next.check, |ui| {
                controls::confirm(
                    ui,
                    &mut next.install,
                    pick(
                        "Yeni kararlı sürümleri otomatik indir ve kur",
                        "Download and install new stable versions automatically",
                    ),
                );
            });
            hint(
                ui,
                pick(
                    "Yalnızca uygulama dosyası güncellenir. Paket SHA-256 ile doğrulanır. Yeni sürüm bir sonraki açılışta çalışır.",
                    "Only the app executable changes. The package is verified with SHA-256. The new version runs on the next launch.",
                ),
            );
            ui.separator();
            if s.checking.is_some() {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(pick("Denetleniyor…", "Checking…"));
                });
            } else {
                match &s.state {
                    State::Idle => {}
                    State::Downloading => {
                        ui.spinner();
                    }
                    State::Current => {
                        ui.colored_label(
                            GREEN,
                            pick(
                                "Daha yeni kararlı sürüm yok.",
                                "No newer stable release is available.",
                            ),
                        );
                    }
                    State::Available(r) => {
                        ui.label(format!(
                            "{} v{}",
                            pick("Yeni sürüm", "Available"),
                            r.version
                        ));
                        install = button(
                            ui,
                            pick("İndir ve kur", "Download and install"),
                            Glyph::Save,
                            true,
                        )
                        .clicked();
                    }
                    State::Installed(v) => {
                        ui.colored_label(
                            GREEN,
                            crate::local_format!(
                                "v{v} kuruldu. Uygulamayı kapatıp yeniden açın.",
                                "v{v} installed. Close and reopen the app."
                            ),
                        );
                    }
                    State::Failed(e) => {
                        ui.colored_label(RED, e);
                    }
                }
                if !matches!(s.state, State::Installed(_) | State::Downloading)
                    && button(
                        ui,
                        pick("Şimdi denetle", "Check now"),
                        Glyph::Refresh,
                        false,
                    )
                    .clicked()
                {
                    s.check(ui.ctx(), false)
                }
            }
            ui.hyperlink_to(
                pick("Sürüm notları", "Release notes"),
                "https://github.com/berksemerci/hackintosh-installer/releases",
            );
        });
        if next != s.prefs {
            match next.save() {
                Err(e) => {
                    self.error = e.to_string();
                    s.saved = false;
                }
                Ok(()) => {
                    let changed = next.english != s.prefs.english;
                    s.prefs = next;
                    s.saved = true;
                    self.error.clear();
                    if !next.install {
                        s.auto_pending = false
                    }
                    if changed {
                        lang::set(next.english);
                        if let Ok(plan) =
                            crate::evaluate(&self.hw, Version::parse(&self.version).ok())
                        {
                            self.plan = plan
                        }
                        self.saved.clear();
                        self.media.result.clear();
                        self.maintenance = Default::default();
                        if matches!(s.state, State::Failed(_)) {
                            s.state = State::Idle
                        }
                        ui.ctx().request_repaint();
                    }
                }
            }
        }
        if s.saved {
            ui.colored_label(GREEN, pick("Ayarlar kaydedildi.", "Settings saved."));
        }
        if install {
            self.install_update(ui.ctx())
        }
    }
}
