//! Ground-contact effects belong to the view. They never enter the combat
//! event stream, so landing a foot cannot change collision order or RNG.
use dnf_runtime::{Session, convert_clip};
use dnf_script::{MotionScript, ScriptSet};
use dnf_sim::{Pose, world::Gait};

const WALK: &str = "character/swordman/effect/animation/chargecrash/dustdashlast.ani";
const RUN: &str = "character/swordman/effect/animation/chargecrash/dustdash.ani";
fn dust_clip(scripts: &ScriptSet, path: &str) -> Option<MotionScript> {
    // These two IMG strips include an opaque black backdrop. Adjust only
    // our short-lived footstep instance, never the original attack clip.
    let mut m = scripts.motion(path)?.clone();
    let strength = if path == RUN { 0.40 } else { 0.23 };
    let count = m.frames.len().max(1) as f32;
    for (i, frame) in m.frames.iter_mut().enumerate() {
        frame.blend = dnf_script::BlendMode::Additive;
        frame.alpha *= strength * (1. - i as f32 / count);
    }
    Some(m)
}

#[derive(Default)]
pub(super) struct Footsteps(pub Vec<Dust>);

pub(super) struct Dust {
    pub motion: MotionScript,
    pub clock: dnf_sim::Clip,
    pub at: f64,
    pub pose: Pose,
    pub scale: f64,
}
impl Footsteps {
    pub fn advance(&mut self, s: &Session, before: f64, from: Pose) -> bool {
        const LIFE: f64 = 320.;
        let w = s.world();
        let a = w.actor();
        let now = w.now();
        if now <= before {
            return false;
        }
        let had_dust = !self.0.is_empty();
        self.0.retain(|d| now - d.at < LIFE);
        if !a.gait.moving()
            || w.active().is_some()
            || a.hp <= 0
            || a.pose.z != 0.
            || (a.pose.x == from.x && a.pose.y == from.y)
        {
            return had_dust;
        }
        let Some(clock) = super::scene::ground_motion(s).and_then(|m| convert_clip(m, 1.)) else {
            return had_dust;
        };
        // Zero-based landing cels in the eight-frame body loops. The fighter
        // lands a frame later at a run; her dash also has a shorter period.
        let running = a.gait == Gait::Run;
        let first = if w.selection().key.job == 1 {
            usize::from(running)
        } else {
            3
        };
        let (path, scale) = if running { (RUN, 0.50) } else { (WALK, 0.28) };
        let start = before.max(now - LIFE);
        for index in [first, first + 4] {
            let Some(frame) = clock.frames.get(index) else {
                continue;
            };
            let base = a.pose_since + frame.start_ms;
            let cycle = ((start - base) / clock.duration_ms).ceil().max(0.);
            let at = base + cycle * clock.duration_ms;
            // Half-open interval: a frame crossing is never emitted twice,
            // even if the display refreshes exactly at a landing.
            if !(start..now).contains(&at) {
                continue;
            }
            let u = (at - before) / (now - before);
            let pose = Pose {
                x: from.x + (a.pose.x - from.x) * u + 14. * a.pose.dir as f64,
                y: from.y + (a.pose.y - from.y) * u + 3.,
                ..a.pose
            };
            let Some(motion) = dust_clip(&s.media().scripts, path) else {
                continue;
            };
            let Some(clock) = convert_clip(&motion, 1.) else {
                continue;
            };
            self.0.push(Dust {
                motion,
                clock,
                at,
                pose,
                scale,
            });
        }
        had_dust || !self.0.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::{have_test_packs, resource_root, test_library};
    use dnf_runtime::{Media, Scenario, convert_clip};
    use std::sync::Arc;

    fn step(f: &mut Footsteps, s: &mut Session, dt: f64) -> bool {
        let before = s.world().now();
        let p = s.world().actor().pose;
        s.advance(dt);
        f.advance(s, before, p)
    }

    #[test]
    fn transparent_dust_keeps_the_floor_visible() {
        let root = resource_root();
        if !have_test_packs(&root) {
            return;
        }
        let media = Media::embedded().unwrap();
        let lib = test_library(&root);
        let color = [100, 65, 45, 255];
        for path in [WALK, RUN] {
            let m = dust_clip(&media.scripts, path).unwrap();
            for f in &m.frames {
                let canvas = dnf_render::render_motion_frame(
                    &lib,
                    &m,
                    f.index,
                    320,
                    160,
                    [180., 110.],
                    1,
                    color,
                )
                .unwrap();
                let pixels = canvas.rgba.chunks_exact(4);
                assert!(
                    pixels.clone().any(|p| p[0] > color[0] + 2),
                    "{path} {} invisible",
                    f.index
                );
                for p in pixels {
                    assert!(
                        p[0] >= color[0] && p[1] >= color[1] && p[2] >= color[2],
                        "{path} {} dark pixel {p:?}",
                        f.index
                    );
                }
            }
        }
    }
    #[test]
    fn dust_tracks_real_foot_plants_then_stays_at_the_takeoff_point() {
        let media = Arc::new(Media::embedded().unwrap());
        for (key, walk, run, cycle) in [("0:1:9", 300., 300., 800.), ("1:2:1", 0., 70., 560.)] {
            let mut session = Session::new(
                media.clone(),
                Scenario::new(key.parse().unwrap(), 0).unwrap(),
            )
            .unwrap();
            let mut fx = Footsteps::default();
            session.input("left", true);
            if walk > 0. {
                assert!(!step(&mut fx, &mut session, walk - 30.));
            }
            assert!(step(&mut fx, &mut session, 100.));
            assert_eq!(fx.0.len(), 1);
            assert_eq!(fx.0[0].at, walk);
            let scale = fx.0[0].scale;
            let planted = fx.0[0].pose;
            assert_eq!(planted.dir, -1);
            assert!(step(&mut fx, &mut session, 50.));
            assert_eq!(planted, fx.0[0].pose);
            assert_ne!(planted.x, session.world().actor().pose.x);
            session.input("left", false);
            assert!(step(&mut fx, &mut session, 340.));
            assert!(fx.0.is_empty());
            assert!(!step(&mut fx, &mut session, 120.));
            session.input("right", true);
            session.input("right", false);
            session.input("right", true);
            let t = session.world().now();
            assert_eq!(session.world().actor().gait, Gait::Run);
            assert!(step(&mut fx, &mut session, run + 45.));
            assert_eq!(fx.0[0].at, t + run);
            assert_eq!(fx.0[0].pose.dir, 1);
            assert!(fx.0[0].scale > scale);
            let m = &fx.0[0].motion;
            assert_eq!(convert_clip(m, 1.).unwrap().duration_ms, 320.);
            assert!(step(&mut fx, &mut session, cycle / 2.));
            assert_eq!(fx.0.last().unwrap().at, t + run + cycle / 2.);
            step(&mut fx, &mut session, 3200.);
            step(&mut fx, &mut session, 500.);
            assert!(fx.0.is_empty(), "no dust at wall");
        }
    }
}
