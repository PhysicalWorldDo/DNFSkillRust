//! Persistent skill timers run after actor updates. In particular a ground
//! area keeps its own origin and clock when the caster begins another action.
use super::*;
use crate::Clip;
impl World {
    pub fn timer(&self, name: &str) -> Option<&Track> {
        self.timelines.iter().find(|a| a.stage.name == name)
    }
    pub(super) fn add_timer(&mut self, owner: Origin, pose: Pose, stage: Stage) {
        let origin = Origin {
            entity: self.next_id(),
            ..owner
        };
        let motion = Motion {
            clock: Clip {
                path: String::new(),
                duration_ms: stage.duration.unwrap_or_default(),
                frames: vec![],
                looped: false,
            },
            cues: vec![],
            markers: vec![],
        };
        let mut t = Track::new(origin, 0, stage, motion, 1., pose, self.now);
        self.signal(&mut t, Signal::Enter);
        self.timelines.push(t);
    }
    pub(super) fn update_timers(&mut self) {
        if self.timelines.is_empty() {
            return;
        }
        let mut active = Vec::new();
        for mut t in std::mem::take(&mut self.timelines) {
            t.elapsed = self.now - t.start;
            if self.actor.hp > 0 && t.elapsed < t.limit {
                self.signal(&mut t, Signal::Update);
                if t.flags & NEXT == 0 {
                    active.push(t);
                    continue;
                }
            }
            self.signal(&mut t, Signal::Exit);
            self.release_draws(t.origin);
        }
        active.append(&mut self.timelines);
        self.timelines = active;
    }
}
