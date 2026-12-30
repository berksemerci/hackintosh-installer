// SPDX-License-Identifier: GPL-3.0-only
use crate::{Result, Value, fs};
use std::{
    cell::Cell,
    path::{Path, PathBuf},
};

thread_local! { static ENGLISH: Cell<bool> = const { Cell::new(false) }; }

pub fn set(english: bool) {
    ENGLISH.set(english)
}
pub fn english() -> bool {
    ENGLISH.get()
}
pub fn pick(tr: &'static str, en: &'static str) -> &'static str {
    if english() { en } else { tr }
}

#[macro_export]
macro_rules! local_format {
    ($tr:literal, $en:literal $(, $arg:expr)* $(,)?) => {
        if $crate::lang::english() {format!($en $(,$arg)*)} else {format!($tr $(,$arg)*)}
    };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Preferences {
    pub english: bool,
    pub check: bool,
    pub install: bool,
}
impl Default for Preferences {
    fn default() -> Self {
        Self {
            english: false,
            check: true,
            install: false,
        }
    }
}
fn path() -> Result<PathBuf> {
    let home = |key: &str| {
        std::env::var_os(key)
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
    };
    let dir = if cfg!(windows) {
        home("APPDATA")
    } else {
        home("XDG_CONFIG_HOME").or_else(|| home("HOME").map(|p| p.join(".config")))
    };
    Ok(dir
        .ok_or(pick(
            "Ayar klasörü bulunamadı",
            "Settings folder unavailable",
        ))?
        .join("hackintosh-installer/settings.json"))
}
impl Preferences {
    fn read(file: &Path) -> Result<Self> {
        let json: Value = serde_json::from_slice(&fs::read(file)?)?;
        let check = json["check_updates"].as_bool().unwrap_or(true);
        Ok(Self {
            english: json["language"] == "en",
            check,
            install: check && json["auto_install"] == true,
        })
    }
    pub fn load() -> Self {
        path().and_then(|p| Self::read(&p)).unwrap_or_default()
    }
    #[cfg(feature = "gui")]
    pub fn save(&self) -> Result<()> {
        self.write(&path()?)
    }
    #[cfg(any(test, feature = "gui"))]
    fn write(&self, path: &Path) -> Result<()> {
        let dir = path.parent().ok_or("settings.json")?;
        fs::create_dir_all(dir)?;
        let f = tempfile::NamedTempFile::new_in(dir)?;
        serde_json::to_writer_pretty(
            f.as_file(),
            &serde_json::json!({"language":if self.english{"en"}else{"tr"},"check_updates":self.check,"auto_install":self.install&&self.check}),
        )?;
        f.as_file().sync_all()?;
        f.persist(path)?;
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn language_changes_text_but_not_hardware_decisions() -> Result<()> {
        let hw = serde_json::json!({"cpu":"Intel Core i7-9700K","chassis_type":3,"board":"Z390","pci":[{"class":"0300","id":"1002:73ff"},{"class":"0200","id":"10ec:8125"}]});
        let evaluate = || crate::evaluate(&hw, Some(crate::graphics::Version::parse("15.0")?));
        set(false);
        let tr = evaluate()?;
        assert!(crate::guide::document(&tr, &[false; 7]).contains("Donanımı doğrulayın"));
        set(true);
        let en = evaluate()?;
        let guide = crate::guide::document(&en, &[false; 7]);
        assert!(guide.contains("Verify your hardware") && guide.contains("Installation guide"));
        assert_eq!(tr["packages"], en["packages"]);
        assert_eq!(tr["advice"]["recommended"], en["advice"]["recommended"]);
        assert_ne!(tr["advice"]["reason"], en["advice"]["reason"]);
        assert!(
            en["compatibility"]["ethernet"][0]["note"]
                .as_str()
                .unwrap()
                .starts_with("Check")
        );
        set(false);
        Ok(())
    }
    #[test]
    fn preferences_round_trip() -> Result<()> {
        let d = tempfile::tempdir()?;
        let file = d.path().join("settings.json");
        let mut p = Preferences {
            english: true,
            check: true,
            install: true,
        };
        p.write(&file)?;
        assert_eq!(Preferences::read(&file)?, p);
        p.check = false;
        p.write(&file)?;
        assert!(!Preferences::read(&file)?.install);
        Ok(())
    }
}
