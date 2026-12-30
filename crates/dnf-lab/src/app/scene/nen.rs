//! The 21007 / 21085 orbs are present before the trial input. Project their
//! own clocks without giving the active skill another hit.
use super::*;
use dnf_sim::world::World;

const BALL: &str = "passiveobject/character/fighter/animation/spiralnen.ani";
const AT_BALL: &str = "passiveobject/character/fighter/animation/atspiralnen/spiralnen.ani";
const AURA: &str = "passiveobject/character/fighter/animation/spiralnen/instilwilltonen/instilwilltonen_nen_aura.ani";

enum Playback {
    Clock(f64),
    Observed(u32),
}

struct Layer {
    path: &'static str,
    pose: Pose,
    playback: Playback,
}

fn pair(p: Pose, ms: f64, seeds: [(f64, f64, i32); 2]) -> Vec<Layer> {
    seeds
        .into_iter()
        .map(|(x, y, dir)| Layer {
            path: BALL,
            pose: idle::orbit(p, ms, x, y, dir, true),
            playback: Playback::Clock(ms),
        })
        .collect()
}

// Male Nen's ordinary five orbs are attached in ground_pose. Suppress that
// source as soon as the close is accepted, even when no final orbs remain.
pub(super) fn male_closed(w: &World) -> bool {
    let key = w.selection().key;
    (key.job, key.branch) == (7, 1) && w.flag("liveNenOff")
}

// The final passive_before sample belongs to the closing input. The separate
// idle window has different unit IDs and cannot supply a phase or a pose here.
fn closing_layers(key: SkillKey, now: f64, var: impl Fn(&str) -> f64) -> Vec<Layer> {
    let (path, object, count) = match (key.job, key.branch) {
        (1, 1) => (BALL, 21007., 2),
        (7, 1) => (AT_BALL, 21085., 5),
        _ => return Vec::new(),
    };
    if var("liveNenObject") != object || var("liveNenCount") != f64::from(count) {
        return Vec::new();
    }
    let start = var("liveNenStart");
    let facing = var("liveNenDir");
    (0..count)
        .filter_map(|i| {
            let field = |suffix: &str| var(&format!("liveNen{i}{suffix}"));
            // Requests and destructors are in different orders. Compare the
            // display clock with each absolute deadline, including sub-ticks.
            if !(start..start + field("End")).contains(&now) {
                return None;
            }
            Some(Layer {
                path,
                pose: Pose {
                    x: var("liveNenX") + facing * field("X"),
                    y: var("liveNenY") + field("Y"),
                    z: var("liveNenZ") + field("Z"),
                    dir: (facing * field("Dir")) as i32,
                },
                playback: Playback::Observed(field("Frame") as u32),
            })
        })
        .collect()
}

fn layers(w: &World) -> Vec<Layer> {
    let key = w.selection().key;
    let a = w.actor();
    if w.flag("liveNenOff") {
        if a.hp <= 0 {
            return Vec::new();
        }
        return closing_layers(key, w.time(), |field| w.var(field));
    }
    if (key.job, key.branch) != (1, 1)
        || a.hp <= 0
        || (w.active().is_none() && a.gait != Gait::Idle)
        || a.passives.get(&40).copied().unwrap_or_default() == 0
        || w.objects().iter().any(|o| o.track.object == Some(21007))
    {
        return Vec::new();
    }
    let p = a.pose;
    // Grounded, stationary launches with a single fixed bag 100 units ahead.
    // The different close-range and mid-air transitions need separate data.
    let launch = [12, 15, 16]
        .into_iter()
        .filter_map(|id| w.last_cast_start(id).map(|start| (id, start)))
        .max_by(|(_, a), (_, b)| a.total_cmp(b));
    if let (Some((id, start)), [bag]) = (launch, w.targets())
        && w.active().is_none_or(|track| track.skill() == id)
        && bag.fixed
        && bag.hp > 0
        && (bag.pose.x - p.x) * f64::from(p.dir) == 100.
        && bag.pose.y == p.y
        && bag.pose.z == 0.
        && p.z == 0.
    {
        let age = w.time() - start;
        // Both replacements start at the front and rotate apart.
        if age >= 2016. {
            return pair(p, age - 2016., [(0., 17., 1), (0., 17., -1)]);
        }
        // First state 3 coordinates and first state 4 time in passive_before.
        let (begin, arrival, origins) = match id {
            12 => (8., 119., [(-10., 17., 44., -1), (-4., 17., 48., -1)]),
            15 => (13., 116., [(-29., -15., 69., 1), (28., -15., 68., -1)]),
            _ => (12., 116., [(24., 15., 66., -1), (-24., 15., 66., 1)]),
        };
        let end = Pose {
            x: bag.pose.x,
            y: bag.pose.y + 1.,
            z: bag.pose.z + 111.,
            dir: -p.dir,
        };
        if age >= arrival {
            return vec![Layer {
                path: AURA,
                pose: end,
                playback: Playback::Clock(age - arrival),
            }];
        }
        // The measured flights accelerate towards the same anchor.
        let t = ((age - begin).max(0.) / (arrival - begin)).powi(2);
        let lerp = |from: f64, to: f64| (from + (to - from) * t).round();
        return origins
            .into_iter()
            .map(|(x, y, z, dir)| Layer {
                path: BALL,
                pose: Pose {
                    x: lerp(p.x + x * f64::from(p.dir), end.x),
                    y: lerp(p.y + y, end.y),
                    z: lerp(p.z + z, end.z),
                    dir: p.dir * dir,
                },
                playback: Playback::Clock(age),
            })
            .collect();
    }
    // State 2 persists during these observed casts. Avoid inventing a
    // trajectory for the other releases or for a disabled Spiral Nen.
    if let Some(t) = w.active()
        && !matches!(
            t.skill(),
            2 | 5 | 6 | 13 | 17 | 30 | 36 | 42 | 46 | 58 | 79 | 84 | 86
        )
    {
        return Vec::new();
    }
    pair(p, w.time(), [(-36., -13., -1), (-40., -12., -1)])
}

impl<'a> StageView<'a> {
    fn nen_layer(&mut self, layer: &Layer) {
        let Some(motion) = self.scripts.motion(layer.path) else {
            self.warning
                .get_or_insert_with(|| format!("缺少念气环绕层 {}", layer.path));
            return;
        };
        match layer.playback {
            Playback::Clock(ms) => self.timed_layer(motion, layer.pose, ms, 1., layer.path == BALL),
            Playback::Observed(frame) => self.sprite(motion, frame, layer.pose, 1., None),
        }
    }

    pub(super) fn draw_actor(&mut self, session: &'a Session) {
        let w = session.world();
        let a = w.actor();
        let mut nen = layers(w);
        nen.sort_by(|l, r| l.pose.y.total_cmp(&r.pose.y));
        let split = nen.partition_point(|l| l.pose.y < a.pose.y);
        for layer in &nen[..split] {
            self.nen_layer(layer);
        }
        let resident = roar::sample(w).or_else(|| dragon::sample(w));
        self.infighter_aura(session, false);
        let body_start = self.sprites.len();
        if let Some(t) = actor_motion_for_scene(w) {
            self.track(t, None);
        } else if resident.is_some()
            && let Some(m) = ground_motion(session)
        {
            // The same resident is already represented by the sampled pose.
            self.ground_layer(
                m,
                self.movement.unwrap_or(a.pose),
                w.time() - a.pose_since,
                1.,
            );
        } else if a.hp > 0 {
            self.ground_actor(session);
        }
        let key = w.selection().key;
        if (key.job, key.branch) == (2, 3) && w.has("camouflage") {
            // Half opacity is a practice cue. Only dim the avatar layers,
            // retaining sampled poses and the independent HS-1 sprites.
            for sprite in &mut self.sprites[body_start..] {
                let frame = &sprite.motion.frames[sprite.frame_index as usize];
                if !frame.images.iter().any(|im| im.path.contains('%')) {
                    continue;
                }
                if let Some(pose) = &mut sprite.transform {
                    pose.alpha *= 128. / 255.;
                } else {
                    sprite.transform = dnf_render::FrameTransform::with_instance(
                        frame, None, [1.; 2], [false; 2], 128, false,
                    );
                }
            }
        }
        self.frenzy(w, body_start);
        self.infighter_outline(w, body_start);
        self.infighter_aura(session, true);
        if let Some(layer) = resident {
            self.resident_layer(layer);
        }
        for layer in &nen[split..] {
            self.nen_layer(layer);
        }
    }
}

#[cfg(test)]
#[path = "nen_tests.rs"]
mod tests;
