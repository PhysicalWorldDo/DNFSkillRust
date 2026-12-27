//! Shared format checks for the build-time route compiler and legacy manifests.
pub(crate) type Route = (String, usize, usize);

#[derive(Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct BasePacks {
    pub images: Vec<String>,
    pub sounds: Vec<String>,
}

#[derive(Clone, Copy)]
pub(crate) enum PackKind {
    Images,
    Sounds,
}

#[derive(Clone, Copy)]
pub(crate) enum Table {
    Base,
    Images,
    Sounds,
}

impl Table {
    pub(crate) fn filename(self) -> &'static str {
        match self {
            Self::Base => "base-packs.json",
            Self::Images => "job-assets/images.json",
            Self::Sounds => "job-assets/sounds.json",
        }
    }
}

impl PackKind {
    pub(crate) fn table(self) -> Table {
        match self {
            Self::Images => Table::Images,
            Self::Sounds => Table::Sounds,
        }
    }

    pub(crate) fn valid_route(self, key: &str, name: &str, offset: usize, size: usize) -> bool {
        let valid = match self {
            PackKind::Images => {
                valid_pack(name)
                    && key == key.to_ascii_lowercase()
                    && key.ends_with(".img")
                    && !key.contains(['\\', ':', '%', '\0'])
                    && !key.split('/').any(|c| matches!(c, "" | "." | ".."))
            }
            PackKind::Sounds => valid_sound(key, name),
        };
        valid && size > 0 && offset.checked_add(size).is_some()
    }
}

pub(crate) fn valid_pack(name: &str) -> bool {
    name.to_ascii_lowercase().starts_with("sprite")
        && name.to_ascii_lowercase().ends_with(".npk")
        && !name.contains(['/', '\\', ':', '\0'])
}

pub(crate) fn valid_sound(key: &str, name: &str) -> bool {
    let Some((category, path)) = key.strip_prefix("sounds/").and_then(|v| v.split_once('/')) else {
        return false;
    };
    let safe = |s: &str| {
        s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
            && !s.is_empty()
            && !s.contains("bgm")
            && !s.contains("music")
    };
    matches!(category, "char" | "creature" | "effect" | "mon" | "stak")
        && path
            .strip_suffix(".ogg")
            .is_some_and(|s| s.split('/').all(safe))
        && name
            .strip_prefix(&format!("sounds_{category}_"))
            .and_then(|s| s.strip_suffix(".npk"))
            .is_some_and(safe)
}
