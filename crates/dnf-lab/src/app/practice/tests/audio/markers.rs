//! Body frames and contact clocks stay separate. A hitbox on the same
//! frame as a sound request is a useful diagnostic, never a hit guarantee.
use super::*;
use dnf_sim::world::Event;

#[derive(Default)]
pub(super) struct Markers {
    motion: Option<(u64, String)>,
    pub rows: Vec<serde_json::Value>,
}

impl Markers {
    pub fn observe(&mut self, game: &Practice, event: &Event) {
        if event.entity != 0 {
            return;
        }
        let frame = match &event.kind {
            EventKind::Motion { path, .. } => {
                self.motion = Some((event.cast, path.clone()));
                return;
            }
            EventKind::Frame { frame } if *frame >= 0 => *frame as usize,
            _ => return,
        };
        let Some((cast, path)) = &self.motion else {
            return;
        };
        if *cast != event.cast {
            return;
        }
        let media = game.session.media();
        let motion = media.resolve(event.skill, path).unwrap();
        let body = &motion.frames[frame];
        for cue in &body.events {
            let Some(tag) = cue.args.first().and_then(dnf_script::Value::as_str) else {
                continue;
            };
            let callback = cue.tag == "offset" && tag.to_ascii_lowercase().contains("sound");
            if !callback && !matches!(cue.tag.as_str(), "play sound" | "play sound option") {
                continue;
            }
            let starts = !body.attack_boxes.is_empty()
                && (frame == 0 || motion.frames[frame - 1].attack_boxes.is_empty());
            self.rows.push(json!({
                "skill":event.skill.id, "cast":event.cast, "time":event.time,
                "path":path, "sha256":motion.source_sha256, "frame":body.index,
                "attack_boxes":body.attack_boxes.len(), "attack_starts":starts,
                "kind":cue.tag, "tag":tag,
            }));
        }
    }
}
