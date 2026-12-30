//! Keyboard commands for free practice. Keep movement live while remembering taps.
use super::{
    SkillKey, SkillRecord,
    keybind::Keymap,
    shortcuts::{self, Bar, Binding},
    six_profession_catalog,
};
use dnf_sim::world::World;
use eframe::egui::Key;

// Maximum interval between presses, in egui input time (seconds).
const GAP: f64 = 0.35;

pub(super) fn label(key: SkillKey, keys: &Keymap) -> Option<String> {
    let code = six_profession_catalog().find(key)?.command()?;
    if (key.job, key.id) == (0, 17) {
        return Some(format!(
            "{} 跳起后连按 {}",
            keys.label(Key::C),
            keys.label(Key::X)
        ));
    }
    let (last, prefix) = code.as_bytes().split_last()?;
    let button = keys.label(match last {
        b'Z' => Key::Z,
        b'S' => Key::Space,
        b'X' => Key::X,
        b'C' => Key::C,
        _ => return None,
    });
    let arrow = |code| {
        keys.label(match code {
            b'U' => Key::ArrowUp,
            b'D' => Key::ArrowDown,
            b'L' => Key::ArrowLeft,
            b'R' => Key::ArrowRight,
            _ => unreachable!(),
        })
    };
    Some(match prefix {
        [] => button.to_owned(),
        [dir, b'&'] => format!("按住 {} + {button}", arrow(*dir)),
        _ => {
            let taps = prefix
                .iter()
                .copied()
                .map(arrow)
                .collect::<Vec<_>>()
                .join(" ");
            format!("{taps} + {button}")
        }
    })
}

#[derive(Default)]
pub(super) struct Buffer {
    taps: [u8; 4],
    last_time: f64,
}

impl Buffer {
    pub fn direction(&mut self, key: Key, now: f64) {
        let dir = match key {
            Key::ArrowUp => b'U',
            Key::ArrowDown => b'D',
            Key::ArrowLeft => b'L',
            Key::ArrowRight => b'R',
            _ => return,
        };
        if now - self.last_time > GAP {
            self.taps.fill(0);
        }
        self.taps.rotate_left(1);
        self.taps[3] = dir;
        self.last_time = now;
    }

    // Keep the longest matching suffix (e.g. ← ← → Z before ← → Z).
    // A literal command beats a mirrored one of the same length. Some
    // branches have distinct skills for both strings.
    fn rank(&self, prefix: &[u8], now: f64, w: &World) -> Option<(usize, bool, bool)> {
        if let [dir, b'&'] = prefix {
            let held = match dir {
                b'U' if w.y_axis() == -1 => b'U',
                b'D' if w.y_axis() == 1 => b'D',
                b'R' | b'L' if w.x_axis() < 0 => b'L',
                b'R' | b'L' if w.x_axis() > 0 => b'R',
                _ => return None,
            };
            // R&Z and R,Z can coexist. A chord wins while the arrow is held.
            // When walking diagonally, the last pressed axis takes precedence.
            return Some((1, true, self.taps[3] == held));
        }
        if !prefix.is_empty() && now - self.last_time > GAP {
            return None;
        }
        let tail = &self.taps[self.taps.len().checked_sub(prefix.len())?..];
        if prefix == tail {
            return Some((prefix.len(), false, true));
        }
        prefix
            .iter()
            .zip(tail)
            .all(|(&a, &b)| match a {
                b'L' => b == b'R',
                b'R' => b == b'L',
                _ => a == b,
            })
            .then_some((prefix.len(), false, false))
    }

    pub fn resolve(&self, key: Key, now: f64, w: &World, bar: &Bar) -> Option<Binding> {
        let button = match key {
            Key::Space => b'S',
            Key::Z => b'Z',
            Key::X => b'X',
            Key::C => b'C',
            _ => return None,
        };
        let selected = w.selection();
        let job = selected.key.profession();
        let catalog = six_profession_catalog();
        let current = catalog.find(selected.key)?;
        // The rift has its own ↑/↓ + Z follow-ups. It must receive the
        // original button before a held ↑ can turn into Ghost Slash.
        if key == Key::Z
            && w.timer("rift").is_some()
            && w.active()
                .is_some_and(|a| a.request().key == SkillKey::new(0, 4, 62))
        {
            return None;
        }
        let skills = &catalog.profession(job.job, job.branch)?.skills;
        let swordman_air = job.job == 0
            && current.is_legacy()
            && matches!(key, Key::X | Key::Z)
            && w.actor().pose.z > 0.;
        let (_, skill) = skills
            .iter()
            .filter_map(|s| {
                let (&last, prefix) = s.command()?.as_bytes().split_last()?;
                if last != button || !shortcuts::standalone(s) {
                    return None;
                }
                let rank = self.rank(prefix, now, w)?;
                // Steering can match a ground chord such as → + Z. Only
                // airborne commands may outrank the plain jump attack here.
                if swordman_air
                    && !prefix.is_empty()
                    && !dnf_skills::registry::supports_air(s.key())
                {
                    return None;
                }
                if prefix.is_empty() && !single_button(w, current, s, button) {
                    return None;
                }
                // Preserve attack cancels (enhanced backstep) and the directional
                // variations of the selected Striker's linked Z action.
                if prefix == b"D&" && current.is_legacy() {
                    if button == b'C' && w.active().is_some() {
                        return None;
                    }
                    if button == b'Z'
                        && job.job == 1
                        && matches!(current.skill, 20 | 124 | 237 | 245)
                    {
                        return None;
                    }
                }
                Some((rank, s))
            })
            .max_by_key(|(rank, _)| *rank)?;
        let key = skill.key();
        let binding = bar
            .index(key)
            .and_then(|slot| bar.slots[slot])
            .unwrap_or_else(|| {
                if key == selected.key {
                    Binding {
                        key,
                        variant: selected.variant,
                    }
                } else {
                    Binding::default_for(skill)
                }
            });
        binding.valid_for(job).then_some(binding)
    }
}

// Several SKLs use the same single button in mutually exclusive states.
// Leave ordinary X, C and linked Z to the existing input path outside them.
fn single_button(w: &World, current: &SkillRecord, skill: &SkillRecord, button: u8) -> bool {
    if !skill.is_legacy() {
        return Binding::default_for(skill).playable();
    }
    let air = w.actor().pose.z > 0.;
    let active = w.active();
    let flow =
        active.is_some_and(|a| a.stage.motion == "106" && matches!(a.skill(), 105 | 108 | 110));
    let counter = w.var("counterUntil") > w.now();
    match (skill.job, skill.skill) {
        (0, 7) => counter,
        (0, 16) | (1, 17) => air,
        (0, 46) | (1, 5) => !air && !counter && current.controls().link.is_none(),
        (0, 11) => active.is_some_and(|a| a.stage.motion == "dashAttack"),
        (0, 17) => air && active.is_some_and(|a| matches!(a.skill(), 0 | 17)),
        (0, 49) => active.is_some_and(|a| a.skill() == 169),
        // Direct Flow Mind uses X to cancel into a basic attack. Its
        // linked stance and the Force stance accept the X derivative.
        (0, 107) => flow && current.skill != 105,
        (0, 108) => flow,
        (0, 190) => active.is_some_and(|a| a.stage.name == "倒地"),
        (1, 84) => active.is_some_and(|a| a.stage.follow_shortcut == Some(84) || a.skill() == 84),
        (1, 190) => active.is_some_and(|a| a.stage.name == "knocked"),
        _ => button == b'S',
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn swift_routes_x_and_c_only_after_landing_in_flow() {
        use dnf_runtime::{Media, Scenario, Session};
        use std::sync::Arc;

        let swift = SkillKey::new(0, 1, 108);
        let bar = Bar::preset(swift.profession());
        let mut sc = Scenario::new(swift, 0).unwrap();
        sc.inputs.clear();
        let mut s = Session::new(Arc::new(Media::embedded().unwrap()), sc).unwrap();
        let resolve = |s: &Session, key| Buffer::default().resolve(key, 1., s.world(), &bar);

        for key in [Key::X, Key::C] {
            assert_eq!(resolve(&s, key), None);
        }
        assert!(s.press_skill(swift, 0));
        s.input("A", false);
        s.advance(117.);
        assert!(s.world().actor().pose.z > 0.);
        assert_eq!(resolve(&s, Key::C), None);
        assert_eq!(resolve(&s, Key::X), None);
        assert!(s.input("X", true));
        s.input("X", false);
        s.advance(39.);
        assert_eq!(s.world().active().unwrap().stage.motion, "114");

        for (key, id) in [(Key::X, 107), (Key::C, 108)] {
            s.reset();
            assert!(s.press_skill(swift, 0));
            s.input("A", false);
            // Returning to Flow does not reset Swift's own cooldown.
            s.advance(if id == 108 { 7300. } else { 546. });
            assert_eq!(s.world().active().unwrap().stage.motion, "106");
            let binding = resolve(&s, key).unwrap();
            assert_eq!(binding.key, SkillKey::new(0, 1, id));
            assert!(s.press_skill(binding.key, binding.variant));
            assert_eq!(s.world().active().unwrap().skill(), id);
            assert_ne!(s.world().active().unwrap().stage.motion, "106");
        }

        s.reset();
        assert!(s.press_skill(SkillKey::new(0, 1, 105), 0));
        s.input("A", false);
        assert_eq!(resolve(&s, Key::C).unwrap().key, swift);
        assert_eq!(resolve(&s, Key::X), None);
        assert!(s.input("X", true));
        assert_eq!(s.world().active().unwrap().stage.name, "basic");
    }

    #[test]
    fn air_chain_shows_both_the_jump_and_repeated_attack() {
        for branch in 1..=5 {
            assert_eq!(
                label(SkillKey::new(0, branch, 17), &Keymap::default()).as_deref(),
                Some("C 跳起后连按 X")
            );
        }
    }

    #[test]
    fn command_table_has_qualified_active_keys_and_displayable_sequences() {
        let mut count = 0;
        let keys = Keymap::default();
        for skill in six_profession_catalog().skills() {
            let Some(code) = skill.command() else {
                continue;
            };
            assert_eq!(skill.kind, super::super::SkillKind::Active);
            let (_, dirs) = code.as_bytes().split_last().unwrap();
            let dirs = dirs.strip_suffix(b"&").unwrap_or(dirs);
            assert!(dirs.len() <= 4 && dirs.iter().all(|d| b"UDLR".contains(d)));
            assert!(label(skill.key(), &keys).is_some(), "{}", skill.key());
            count += 1;
        }
        assert_eq!(count, 2336);
        assert_eq!(label(SkillKey::new(14, 1, 30), &keys), None);
    }
}
