//! Translate keyboard events at the UI boundary. The defaults are the logical
//! inputs understood by practice, including the fourteen ordered skill slots.
use super::{
    egui::{Key, Modifiers},
    shortcuts::KEYS,
    write_settings,
};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, fs, path::Path};

mod editor;
pub(super) use editor::Editor;
#[cfg(test)]
mod tests;

const BASIC: [(Key, &str); 10] = [
    (Key::ArrowLeft, "向左"),
    (Key::ArrowRight, "向右"),
    (Key::ArrowUp, "向上"),
    (Key::ArrowDown, "向下"),
    (Key::X, "普通攻击"),
    (Key::C, "跳跃"),
    (Key::Z, "关联动作"),
    (Key::Space, "技能指令"),
    (Key::V, "手动演练"),
    (Key::ShiftLeft, "受击 / 柔化"),
];

const MODIFIERS: [Key; 6] = [
    Key::ShiftLeft,
    Key::ShiftRight,
    Key::ControlLeft,
    Key::ControlRight,
    Key::AltLeft,
    Key::AltRight,
];

pub(super) fn allows_press(key: Key, modifiers: Modifiers) -> bool {
    MODIFIERS.contains(&key) || !(modifiers.ctrl || modifiers.command || modifiers.alt)
}

// Only physical modifier presses routed to gameplay count. ModifiersChanged
// collapses both sides and may describe a key already held on closing F2.
#[derive(Default)]
pub(super) struct HeldModifiers {
    held: [bool; MODIFIERS.len()],
}

impl HeldModifiers {
    pub(super) fn accepts(&self, key: Key, mods: Modifiers) -> bool {
        allows_press(key, mods)
            || (!mods.mac_cmd
                && (!mods.ctrl && !mods.command || self.held[2] || self.held[3])
                && (!mods.alt || self.held[4] || self.held[5]))
    }

    pub(super) fn route(&mut self, keys: &Keymap, key: Key, pressed: bool) -> Option<Key> {
        let action = keys.logical(key);
        let Some(index) = MODIFIERS.iter().position(|&k| k == key) else {
            return action;
        };
        // Both Shift keys used to simulate a hit. Keep that alias until either
        // side is customized, and release only when the last side comes up.
        let shared_shift = index < 2
            && keys.logical(Key::ShiftLeft) == Some(Key::ShiftLeft)
            && keys.logical(Key::ShiftRight).is_none();
        let action = if shared_shift {
            Key::ShiftLeft
        } else {
            action?
        };
        self.held[index] = pressed;
        if shared_shift && self.held[1 - index] {
            return None;
        }
        Some(action)
    }
}

fn allowed(key: Key) -> bool {
    key != Key::K
        && ((Key::Num0..=Key::Z).contains(&key)
            || MODIFIERS.contains(&key)
            || (Key::F6..=Key::F12).contains(&key)
            || matches!(
                key,
                Key::ArrowLeft
                    | Key::ArrowRight
                    | Key::ArrowUp
                    | Key::ArrowDown
                    | Key::Space
                    | Key::Insert
                    | Key::Delete
                    | Key::Home
                    | Key::End
                    | Key::PageUp
                    | Key::PageDown
                    | Key::Comma
                    | Key::Period
                    | Key::Slash
                    | Key::Semicolon
                    | Key::Quote
                    | Key::OpenBracket
                    | Key::CloseBracket
                    | Key::Backslash
                    | Key::Backtick
                    | Key::Minus
                    | Key::Equals
                    | Key::Plus
            ))
}

// Keep alphabetic shortcuts local to the user's keyboard layout. For digits
// and punctuation Shift may change the symbol between press and release.
pub(super) fn event_key(key: Key, physical: Option<Key>) -> Key {
    if (Key::A..=Key::Z).contains(&key) {
        key
    } else {
        physical.unwrap_or(key)
    }
}

fn caption(key: Key) -> &'static str {
    match key {
        Key::ArrowLeft => "←",
        Key::ArrowRight => "→",
        Key::ArrowUp => "↑",
        Key::ArrowDown => "↓",
        Key::Space => "空格",
        Key::ShiftLeft => "左Shift",
        Key::ShiftRight => "右Shift",
        Key::ControlLeft => "左Ctrl",
        Key::ControlRight => "右Ctrl",
        Key::AltLeft => "左Alt",
        Key::AltRight => "右Alt",
        Key::Insert => "Ins",
        Key::Delete => "Del",
        Key::PageUp => "PgUp",
        Key::PageDown => "PgDn",
        Key::Quote => "'",
        _ => key.symbol_or_name(),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Keymap {
    basic: [Key; BASIC.len()],
    slots: [Key; KEYS.len()],
}

impl Default for Keymap {
    fn default() -> Self {
        Self {
            basic: BASIC.map(|b| b.0),
            slots: KEYS,
        }
    }
}

#[derive(Deserialize, Serialize)]
struct Saved {
    version: u32,
    bindings: BTreeMap<String, String>,
}

impl Keymap {
    fn pairs(&self) -> impl Iterator<Item = (Key, Key)> {
        BASIC
            .iter()
            .map(|b| b.0)
            .zip(self.basic)
            .chain(KEYS.into_iter().zip(self.slots))
    }

    pub(super) fn logical(&self, key: Key) -> Option<Key> {
        self.pairs().find(|&(_, actual)| actual == key).map(|p| p.0)
    }

    pub(super) fn label(&self, logical: Key) -> &'static str {
        caption(
            self.pairs()
                .find(|&(k, _)| k == logical)
                .map_or(logical, |p| p.1),
        )
    }

    pub(super) fn slot_label(&self, index: usize) -> &'static str {
        caption(self.slots[index])
    }

    pub(super) fn slot_for(&self, key: Key) -> Option<usize> {
        self.slots.iter().position(|&actual| actual == key)
    }

    // Exchange both assignments in the draft, even across the basic/slot
    // boundary. No action becomes unreachable when adopting e.g. WASD.
    pub(super) fn bind(&mut self, logical: Key, key: Key) -> bool {
        if !allowed(key) {
            return false;
        }
        let Some((_, old)) = self.pairs().find(|&(k, _)| k == logical) else {
            return false;
        };
        for actual in self.basic.iter_mut().chain(&mut self.slots) {
            if *actual == key {
                *actual = old;
            } else if *actual == old {
                *actual = key;
            }
        }
        true
    }

    pub(super) fn load(path: &Path) -> Result<Self> {
        let bytes = match fs::read(path) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Self::default()),
            other => other?,
        };
        let mut saved: Saved = serde_json::from_slice(&bytes)?;
        match saved.version {
            1 => {
                // Version 1 hard-wired both Shift keys to the simulation's "shift" action.
                ensure!(
                    saved
                        .bindings
                        .insert(Key::ShiftLeft.name().into(), Key::ShiftLeft.name().into())
                        .is_none(),
                    "重复的受击键位"
                );
            }
            2 => {}
            _ => anyhow::bail!("键位版本不符"),
        }
        let mut keys = Self::default();
        ensure!(
            saved.bindings.len() == BASIC.len() + KEYS.len(),
            "键位数量不符"
        );
        let mut used = std::collections::BTreeSet::new();
        for actual in keys.basic.iter_mut().chain(&mut keys.slots) {
            let key = saved
                .bindings
                .get(actual.name())
                .and_then(|name| Key::from_name(name))
                .context("缺少键位或键名无效")?;
            ensure!(
                allowed(key) && used.insert(key),
                "保留或重复键位 {}",
                key.name()
            );
            *actual = key;
        }
        Ok(keys)
    }

    fn save(&self, path: &Path) -> Result<()> {
        let bindings = self
            .pairs()
            .map(|(k, v)| (k.name().into(), v.name().into()))
            .collect();
        write_settings(
            path,
            &Saved {
                version: 2,
                bindings,
            },
        )
    }
}
