// SPDX-License-Identifier: GPL-3.0-only
use crate::Result;
use serde_json::{Value, json};

#[derive(Clone, Copy, Debug, PartialOrd, Ord, PartialEq, Eq)]
pub struct Version(u16, u16, u16);

impl Version {
    pub fn major(self) -> u16 {
        self.0
    }
    pub fn parse(input: &str) -> Result<Self> {
        let mut parts = [0; 3];
        let fields: Vec<_> = input.split('.').collect();
        if !(2..=3).contains(&fields.len()) {
            return Err("macOS: 12.1 veya 10.15.1 biçimini kullanın".into());
        }
        for (i, field) in fields.iter().enumerate() {
            if !field.bytes().all(|b| b.is_ascii_digit()) {
                return Err("Geçersiz sürüm".into());
            }
            parts[i] = field.parse()?;
        }
        match parts {
            [10, 13..=15, _] | [11..=15 | 26, _, _] => Ok(Self(parts[0], parts[1], parts[2])),
            _ => Err("Kapsam dışı macOS sürümü".into()),
        }
    }
    pub fn label(self) -> String {
        format!("{}.{}.{}", self.0, self.1, self.2)
    }
}

// https://dortania.github.io/GPU-Buyers-Guide/modern-gpus/amd-gpu.html
// A lower bound alone cannot establish compatibility.
pub fn navi_minimum(id: &str) -> Option<Version> {
    match id {
        "1002:73ff" | "1002:73e3" => Some(Version(12, 1, 0)),
        "1002:73bf" | "1002:73a3" => Some(Version(11, 4, 0)),
        "1002:731f" | "1002:7340" | "1002:7341" | "1002:7312" => Some(Version(10, 15, 1)),
        _ => None,
    }
}

pub fn assess(id: &str, target: Option<Version>) -> (Value, bool, &'static str) {
    let minimum = navi_minimum(id);
    let (status, select, note) = match (id, minimum, target) {
        (_, Some(min), Some(t)) if t < min => (
            "below_minimum",
            false,
            "Hedef macOS bu GPU için gereken en düşük sürümün altında.",
        ),
        (_, Some(_), _) | ("1002:67df" | "8086:3e92", _, _) => (
            "candidate",
            true,
            "GPU alt modeli ve hedef macOS sürümünde destek ayrıca doğrulanmalı.",
        ),
        ("8086:4680" | "8086:a780" | "8086:4690" | "8086:a782", _, _) => (
            "unsupported",
            false,
            "Bu Intel Xe grafik birimi için macOS hızlandırma desteği yok.",
        ),
        (gpu, _, _) if gpu.starts_with("10de:") => (
            "review",
            false,
            "NVIDIA modeli kontrol edilmeli. GeForce RTX için macOS hızlandırma desteği yok.",
        ),
        _ => (
            "unknown",
            false,
            "GPU uyumluluğu bilinmiyor. Grafik hızlandırmayı kontrol edin.",
        ),
    };
    (
        json!({"id":id,"minimum_macos":minimum.map(Version::label),"status":status,"note":note}),
        select,
        note,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn limits() {
        for (id, old, min) in [
            ("1002:73ff", "12.0.1", "12.1"),
            ("1002:73bf", "11.3", "11.4"),
            ("1002:731f", "10.15", "10.15.1"),
        ] {
            assert!(!assess(id, Some(Version::parse(old).unwrap())).1);
            assert!(assess(id, Some(Version::parse(min).unwrap())).1);
        }
        assert!(Version::parse("12.10").unwrap() > Version::parse("12.2").unwrap());
    }
    #[test]
    fn malformed() {
        for s in ["12", "12.a", "12.1.0.1", "-1.2", "21.0", "12."] {
            assert!(Version::parse(s).is_err())
        }
    }
}
