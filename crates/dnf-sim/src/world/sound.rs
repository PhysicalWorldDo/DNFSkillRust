use super::*;
use crate::media::SoundSelection;

#[derive(Clone, Copy)]
enum CueKind {
    Skill,
    Contact,
    Cooldown,
}

impl World {
    pub fn weapon_cue(&self, k: dnf_core::SkillKey, i: usize) -> Option<&str> {
        let key = self.media_key(k);
        self.library
            .cue(key, &format!("{}{i}", self.actor.weapon), 0)
            .or_else(|| self.library.cue(key, &format!("weapon{i}"), 0))
    }
    pub(super) fn voice(&mut self, origin: Origin, key: &str, pos: Pose, contact: bool, depth: u8) {
        let kind = if contact {
            CueKind::Contact
        } else {
            CueKind::Skill
        };
        self.resolve_cue(origin, key, key, pos, kind, depth);
    }
    pub(super) fn cooldown_voice(&mut self, origin: Origin, key: &str) {
        self.resolve_cue(origin, key, key, self.actor.pose, CueKind::Cooldown, 0);
    }
    fn resolve_cue(
        &mut self,
        origin: Origin,
        requested: &str,
        key: &str,
        pos: Pose,
        kind: CueKind,
        depth: u8,
    ) {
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
            let gain = if group.voice && !group.mix_with_effects {
                0.32
            } else if matches!(kind, CueKind::Contact) {
                0.10
            } else {
                0.18
            };
            self.emit(
                origin,
                EventKind::Voice {
                    key: requested.into(),
                    actual: key.into(),
                    file: file.into(),
                    pan: if group.ignore_3d {
                        0.
                    } else {
                        ((pos.x - 785.) / 1000.).clamp(-0.65, 0.65) as f32
                    },
                    gain,
                    duplicate_limit: group.duplicate_limit,
                },
            );
            return;
        }
        let roll = match group.selection {
            SoundSelection::All => 0,
            SoundSelection::Unresolved { reason } => {
                let event = EventKind::UnresolvedVoice {
                    key: requested.into(),
                    tag: key.into(),
                    reason: reason.into(),
                };
                self.emit(origin, event);
                return;
            }
            SoundSelection::Sequential { steps } => {
                // One cursor per tag in this World. Starting another practice
                // session resets it without touching the weighted-choice RNG.
                let cursor = self.sound_sequences.entry(key.into()).or_default();
                let index = *cursor;
                *cursor = if index + 1 < steps { index + 1 } else { 0 };
                index
            }
            SoundSelection::Weighted { weight, program } => {
                let rng = match kind {
                    CueKind::Cooldown => &mut self.rng.cooldown_voice,
                    CueKind::Skill | CueKind::Contact => &mut self.rng.sound,
                };
                let mut draw = || (rng.next_unit() * f64::from(weight)) as u32;
                match program {
                    Some(program) => *self
                        .programs
                        .entry((origin.cast, program.into()))
                        .or_insert_with(draw),
                    None => draw(),
                }
            }
        };
        let selected = if roll == 0 {
            group
        } else {
            self.library.sound(key, roll).unwrap()
        };
        let keys = selected
            .keys
            .into_iter()
            .map(str::to_owned)
            .collect::<Vec<_>>();
        for child in keys {
            self.resolve_cue(origin, requested, &child, pos, kind, depth + 1);
        }
    }
}
