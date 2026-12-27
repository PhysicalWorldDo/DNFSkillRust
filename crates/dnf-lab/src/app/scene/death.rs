//! 7142 Death Crisis. The draw receipts keep the actor at (613,255,0)
//! throughout. Only change the projection of the combat layers, never poses.
use super::{RgbaCanvas, SkillKey};
use dnf_script::BlendMode;
use dnf_sim::world::World;

const KEY: SkillKey = SkillKey::new(2, 1, 338);
const START: &str = "character/gunner/animation/deathcrisisstart_body.ani";
const BODY: &str = "character/gunner/animation/deathcrisisbody_body.ani";
const END: &str = "character/gunner/animation/deathcrisisend_body.ani";

#[derive(Default, Clone, Copy, PartialEq, Debug)]
pub(super) struct View {
    pub black: u8,
    pub white: u8,
    travel: Option<f32>,
}

fn ramp(progress: f64) -> u8 {
    (255. * progress.clamp(0., 1.)).round() as u8
}

// The two independent WGC windows show a common white component behind
// the bag but in front of the actor. Only approximate that component.
// It persists after End. This is not the ANI's separate #89 bottom flash.
fn white(ms: f64) -> u8 {
    ramp(((ms - 5560.) / 250.).min((6600. - ms) / 600.))
}

impl View {
    pub fn sample(world: &World) -> Self {
        let Some((request, at, end)) = world.last_cast() else {
            return Self::default();
        };
        if request.key != KEY || request.variant != 0 || request.level != 4 {
            return Self::default();
        }
        let elapsed = world.now() - at;
        if let Some(reason) = end {
            return if reason == "complete" && world.active().is_none() {
                Self {
                    white: white(elapsed),
                    ..Self::default()
                }
            } else {
                Self::default()
            };
        }
        let Some(t) = world.active().filter(|t| t.request().key == KEY) else {
            return Self::default();
        };
        match (t.index, t.motion.clock.path.as_str()) {
            // createFlashScreen, four 60ms cels. NPCs dim along with the room.
            (0, START) => Self {
                black: ramp(t.elapsed / 240.),
                ..Self::default()
            },
            (1, BODY) => Self {
                black: 255,
                ..Self::default()
            },
            // At the 105% restart the bag support jumps from 120 to 153px.
            // The camera uses wall time, not the accelerated ANI clock.
            (2, BODY) => Self {
                black: 255,
                travel: Some(((world.now() - t.start) / 180.).clamp(0., 1.) as f32),
                white: 0,
            },
            (3, BODY) => Self {
                black: 255,
                travel: Some(1.),
                white: white(elapsed),
            },
            // Both trials return to the room as End starts. Do not run
            // the camera file's remaining pauses over the next cast.
            (4, END) => Self {
                white: white(elapsed),
                ..Self::default()
            },
            _ => Self::default(),
        }
    }

    pub fn project(self, [x, y]: [f32; 2], center: f32, scale: f32, dir: i32) -> [f32; 2] {
        let Some(p) = self.travel else {
            return [x, y];
        };
        // character/cameradata/deathcrisis.cam: wide zoom, move 320 70 180.
        // The starting vertical crop (85 room units) is from the 7142
        // support height at zoom entry, not a general camera rule.
        let crop = 85. + (70. - 85.) * p;
        [
            center + (x - center - dir as f32 * 320. * scale * p) * self.zoom(),
            (y - crop * scale) * self.zoom(),
        ]
    }

    pub fn zoom(self) -> f32 {
        if self.travel.is_some() { 1.28 } else { 1. }
    }

    pub fn darken(self, canvas: &mut RgbaCanvas) {
        if (1..255).contains(&self.black) {
            canvas.wash([0, 0, 0, self.black], BlendMode::Normal);
        }
    }

    pub fn brighten(self, canvas: &mut RgbaCanvas) {
        if self.white > 0 {
            canvas.wash([255, 255, 255, self.white], BlendMode::Additive);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dnf_runtime::{Media, Scenario, Session};
    use std::sync::Arc;

    #[test]
    fn support_height_and_width_follow_the_wide_camera_only_in_body() {
        let original = [1009.375, 370.];
        let anchor = |travel| {
            let view = View {
                travel,
                ..View::default()
            };
            view.project(original, 850., 1.59375, 1)
        };
        assert_eq!(anchor(None), original);
        let [x0, y0] = anchor(Some(0.));
        let [x1, y1] = anchor(Some(1.));
        assert!((x0 - x1 - 652.8).abs() < 0.001);
        assert!((x1 - 401.2).abs() < 0.001);
        assert!((y0 - 300.).abs() < 1.);
        assert!((y1 - 330.).abs() < 1.);
        assert!((anchor(Some(0.5))[0] - (x0 + x1) / 2.).abs() < 0.001);
        let view = View {
            travel: Some(1.),
            ..View::default()
        };
        assert_eq!((120. * view.zoom()).floor(), 153.);
        assert_eq!(View::default().zoom(), 1.);
    }

    #[test]
    fn washes_leave_foreground_and_alpha_independent() {
        let mut canvas = RgbaCanvas::new(1, 1, [120, 80, 42, 255]);
        let half = View {
            black: ramp(0.5),
            ..View::default()
        };
        half.darken(&mut canvas);
        assert_eq!(&canvas.rgba, &[60, 40, 21, 255]);
        let bright = View {
            white: white(6300.),
            ..View::default()
        };
        bright.brighten(&mut canvas);
        assert_eq!(&canvas.rgba, &[188, 168, 149, 255]);
        assert_eq!(white(5500.), 0);
        assert_eq!(white(5850.), 255);
        assert_eq!(white(6100.), 213);
        assert_eq!(white(6600.), 0);
    }

    fn trial() -> Option<Session> {
        let media = Arc::new(Media::embedded().unwrap());
        if !media.scripts.skills.contains_key(&KEY) {
            return None;
        }
        let mut scene = Scenario::new(KEY, 0).unwrap();
        scene.options = serde_json::json!({
            "level":4,"variant":0,"x":613,"y":255,"z":0,"dir":1,"stepMs":4.172,
            "targets":[{"mode":"lock","x":713,"y":255}]
        });
        Some(Session::new(media, scene).unwrap())
    }

    #[test]
    fn actual_trial_advances_and_resets_without_mutating_world_coordinates() {
        let Some(mut session) = trial() else { return };
        let view = |s: &Session| View::sample(s.world());
        assert_eq!(view(&session), View::default());
        assert!(session.press_skill(KEY, 0));
        session.advance(130.);
        assert!((128..=145).contains(&view(&session).black));
        session.advance(200.);
        let pan = view(&session);
        assert_eq!(pan.black, 255);
        assert!((0.3..0.6).contains(&pan.travel.unwrap()));
        session.advance(200.);
        assert_eq!(view(&session).travel, Some(1.));
        session.advance(5300.);
        let before = session.world().actor().pose;
        let target = session.world().targets()[0].pose;
        assert_eq!(
            view(&session),
            View {
                black: 255,
                white: 255,
                travel: Some(1.)
            }
        );
        assert_eq!(session.world().actor().pose, before);
        assert_eq!(session.world().targets()[0].pose, target);
        assert_eq!((before.x, target.x), (613., 713.));
        session.advance(180.);
        assert_eq!(view(&session).travel, None);
        assert_eq!(view(&session).black, 0);
        assert!(view(&session).white > 230);
        session.drain_events();
        session.advance(600.);
        assert_eq!(view(&session), View::default());
        session.reset();
        assert_eq!(view(&session), View::default());
        session.play_to(330.);
        assert_eq!(view(&session), pan);
        session.reset();
        assert_eq!(view(&session), View::default());
        assert!(session.press_skill(SkillKey::new(2, 1, 4), 0));
        session.advance(130.);
        assert_eq!(view(&session), View::default());
    }
}
