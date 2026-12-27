use super::*;
impl World {
    pub fn weapon_cue(&self, k: dnf_core::SkillKey, i: usize) -> Option<&str> {
        let key = self.media_key(k);
        self.library
            .cue(key, &format!("{}{i}", self.actor.weapon), 0)
            .or_else(|| self.library.cue(key, &format!("weapon{i}"), 0))
    }
    pub(super) fn voice(&mut self, origin: Origin, key: &str, pos: Pose, contact: bool, depth: u8) {
        if key.is_empty() || depth > 8 {
            return;
        }
        let Some(group) = self.library.sound(key, 0) else {
            self.emit(
                origin,
                EventKind::Missing {
                    kind_name: "voice",
                    name: key.to_owned(),
                },
            );
            return;
        };
        if let Some(file) = group.file {
            let gain = if group.voice {
                0.32
            } else if contact {
                0.10
            } else {
                0.18
            };
            self.emit(
                origin,
                EventKind::Voice {
                    key: key.into(),
                    actual: key.into(),
                    file: file.into(),
                    pan: ((pos.x - 785.) / 1000.).clamp(-0.65, 0.65) as f32,
                    gain,
                },
            );
            return;
        }
        let roll = if !group.random {
            0
        } else if let Some(program) = group.program {
            *self
                .programs
                .entry((origin.cast, program.into()))
                .or_insert_with(|| (self.rng.sound.next_unit() * group.weight as f64) as u32)
        } else {
            (self.rng.sound.next_unit() * group.weight as f64) as u32
        };
        let keys = self
            .library
            .sound(key, roll)
            .unwrap()
            .keys
            .into_iter()
            .map(str::to_owned)
            .collect::<Vec<_>>();
        for child in keys {
            self.voice(origin, &child, pos, contact, depth + 1);
        }
    }
}
