//! A shared camera offset for the room, NPCs and combat layers.
use super::*;
use dnf_runtime::Session;

mod abyss;
#[cfg(test)]
mod abyss_tests;
mod tempest;
mod vehemens;

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Pan {
    dx: i32,
    dy: i32,
}
impl Pan {
    pub fn shaken(self, room: &RoomScript, [x, y]: [f32; 2]) -> Self {
        if x == 0. && y == 0. {
            return self;
        }
        let [left, right] = margins(room);
        Self {
            dx: (self.dx - (x * room.view_scale).round() as i32).clamp(-left, right),
            dy: self.dy - (y * room.view_scale).round() as i32,
        }
    }

    pub fn project(self, anchor: [f32; 2]) -> [f32; 2] {
        [anchor[0] - self.dx as f32, anchor[1] - self.dy as f32]
    }
    pub fn recorded(room: &RoomScript, [dx, dy]: [i32; 2]) -> Result<Self> {
        let [left, right] = margins(room);
        anyhow::ensure!(
            (-left..=right).contains(&dx) && dy >= 0,
            "采集相机超出房间范围"
        );
        Ok(Self { dx, dy })
    }
    pub fn follow(room: &RoomScript, ground: [f32; 2]) -> Self {
        // StageBoard.render keeps the actor within 49% of a half screen
        // from the home camera. Do not pan beyond the actual map tiles.
        let half = room.canvas[0] as f32 * 0.5;
        let x = ground[0] - half;
        let [left, right] = margins(room);
        let dx = (x - x.clamp(-0.49 * half, 0.49 * half)).round() as i32;
        // Reserve the two skill rows and the downward reach of the sword.
        // Follow the ground, never the height of a jump or airborne cast.
        let dy = (ground[1]
            - (room.canvas[1] as f32 - 186. * room.canvas[0] as f32 / PREVIEW_WIDTH as f32))
            .round() as i32;
        Self {
            dx: dx.clamp(-left, right),
            dy: dy.max(0),
        }
    }
}

fn margins(room: &RoomScript) -> [i32; 2] {
    let left = room.crop[0];
    let right = room.source_size[0] as f32 * room.view_scale - left - room.canvas[0] as f32;
    [left.max(0.) as i32, right.max(0.) as i32]
}

// The 7142 recordings start at x=613, pan=-238. The camera moves only
// beyond the nearest edge of a 100-unit horizontal band. Keep the center
// in world coordinates until projecting the complete room.
const TRIAL_HOME: f64 = 613.;
const TRIAL_PAN: i32 = -238;

fn trial_origin(room: &RoomScript) -> i32 {
    (TRIAL_PAN as f32 * room.canvas[0] as f32 / PREVIEW_WIDTH as f32).round() as i32
}
const HALF_BAND: f64 = 50.;

#[derive(Clone, Copy)]
pub(super) struct Trial {
    center: f64,
    role: Option<(u32, u32)>,
}

impl Default for Trial {
    fn default() -> Self {
        Self {
            center: TRIAL_HOME,
            role: None,
        }
    }
}

impl Trial {
    /// The 7142 room uses the same camera for every profession. Fixed-pan
    /// and ordinary recordings opt out and break the continuation chain.
    pub fn begin(&mut self, key: SkillKey, enabled: bool, continuing: bool) -> bool {
        let role = (key.job, key.branch);
        if !enabled {
            *self = Self::default();
            return false;
        }
        if !continuing || self.role != Some(role) {
            self.center = TRIAL_HOME;
        }
        self.role = Some(role);
        true
    }

    // A recording may start after the player has already moved. Only seed
    // the center. Normal tracking, room bounds and skill cameras still run.
    pub(super) fn start_at(&mut self, center: f64) {
        self.center = center;
    }

    fn observe(&mut self, x: f64) {
        self.center = self.center.clamp(x - HALF_BAND, x + HALF_BAND);
    }

    pub fn pan(&mut self, room: &RoomScript, p: dnf_sim::Pose) -> Pan {
        self.observe(p.x);
        let ground = entity_anchor(room, p.x as f32, p.y as f32, 0.);
        let mut pan = Pan::follow(room, ground);
        let [left, right] = margins(room);
        let shift = ((self.center - TRIAL_HOME) * f64::from(room.view_scale)).round() as i32;
        pan.dx = (trial_origin(room) + shift).clamp(-left, right);
        pan
    }

    pub fn session_pan(&mut self, room: &RoomScript, session: &Session) -> Pan {
        self.session_pan_at(room, session, session.world().actor().pose)
    }

    fn session_pan_at(&mut self, room: &RoomScript, session: &Session, pose: dnf_sim::Pose) -> Pan {
        let w = session.world();
        // Keep observing the ordinary dead band even during a cutscene.
        // Returning to idle must restore its center, not the cutscene focus.
        let mut pan = self.pan(room, pose);
        if let Some(focus) = vehemens::pan(self, room, w, pan) {
            return focus;
        }
        if let Some(focus) = tempest::pan(self, room, w, pan) {
            return focus;
        }
        if let Some(focus) = abyss::pan(*self, room, w) {
            return focus;
        }
        let Some(t) = w.active().filter(|t| {
            t.request().key == SkillKey::new(0, 1, 114)
                && t.motion.clock.path
                    == "character/swordman/animation/newcertainexterminationbody_body.ani"
        }) else {
            return pan;
        };
        // CertainExtermination, measured in two independent 7142 casts.
        // Room landmarks settle 159 px left and 8 px up. At the second
        // sweep the artwork advances another 100 world units ahead.
        let ms = w.time() - t.start;
        let ahead = if ms < t.frame_start(14) {
            0.
        } else {
            let start = t.frame_start(61);
            let end = t.frame_start(76);
            let remaining = ((end - ms) / (end - start)).clamp(0., 1.);
            200. * remaining * remaining - 100.
        };
        let height = if ms < t.frame_start(53) {
            5. + 60. * (1. - ms / 200.).clamp(0., 1.)
        } else {
            55.
        };
        let center = pose.x + f64::from(pose.dir) * ahead;
        let [left, right] = margins(room);
        let scale = f64::from(room.view_scale);
        pan.dx = (trial_origin(room) + ((center - TRIAL_HOME) * scale).round() as i32)
            .clamp(-left, right);
        pan.dy += (height * scale).round() as i32;
        pan
    }

    /// A seek or a sparse capture can cross an outward movement and its
    /// return before the next requested image. Observe each simulation step.
    pub fn play_to(&mut self, session: &mut Session, until: f64) {
        self.observe(session.world().actor().pose.x);
        loop {
            let w = session.world();
            let next = if w.now() == 0. && w.custom_steps() {
                session.scene().options["updateSteps"][0]
                    .as_f64()
                    .unwrap_or(w.next_world_update())
            } else {
                w.next_world_update()
            };
            if next >= until || next <= w.time() {
                break;
            }
            session.play_to(next);
            self.observe(session.world().actor().pose.x);
            vehemens::observe(self, session.world());
        }
        session.play_to(until);
        self.observe(session.world().actor().pose.x);
        vehemens::observe(self, session.world());
    }
}

/// The UI owns the actual session and may reset and seek it in one update.
/// Follow the same scenario independently for guided playback only. This
/// avoids consuming its live input, event queue, or combat random stream.
#[derive(Default)]
pub(super) struct Interactive {
    trial: Trial,
    time: f64,
    guide: Option<Box<Session>>,
}

impl Interactive {
    pub fn pan(
        &mut self,
        room: &RoomScript,
        session: &Session,
        guided: bool,
        movement: Option<dnf_sim::Pose>,
    ) -> Option<Pan> {
        let w = session.world();
        let scene = session.scene();
        let changed = self.guide.as_ref().is_some_and(|g| {
            let prior = g.scene();
            prior.key != scene.key
                || prior.options != scene.options
                || prior.inputs.len() != scene.inputs.len()
                || prior.inputs.iter().zip(&scene.inputs).any(|(a, b)| {
                    a.time != b.time || a.key != b.key || a.down != b.down || a.params != b.params
                })
        });
        let continuing = !changed && self.guide.is_some() == guided && w.time() >= self.time;
        self.trial.begin(scene.key, true, continuing);
        self.time = w.time();
        if guided {
            if changed || self.guide.is_none() {
                self.guide = Some(Box::new(
                    Session::new(session.media().clone(), scene.clone()).ok()?,
                ));
            }
            let replay = self.guide.as_mut()?;
            if replay.world().time() > self.time {
                replay.reset();
            }
            self.trial.play_to(replay, self.time);
            replay.drain_events();
        } else {
            self.guide = None;
            if w.now() > 0. {
                self.trial.observe(w.tick_origin().x);
                // A collision substep's previous pose can be ahead of the
                // on-screen actor. Follow the same sample as the costume.
                if let Some(pose) = movement {
                    return Some(self.trial.session_pan_at(room, session, pose));
                }
                self.trial.observe(w.actor().previous.x);
            }
        }
        Some(self.trial.session_pan(room, session))
    }
}

/// Scale the complete tile sheet once. Scrolling then requires only a
/// contiguous copy per output row, with the map's own floor strip below it.
pub(super) struct Backdrop {
    sheet: Arc<RgbaCanvas>,
    canvas: [u32; 2],
    left: i32,
    floor: u32,
}
impl Backdrop {
    pub fn new(lib: &ResourceLibrary, room: &RoomScript) -> Result<Self> {
        let [left, right] = margins(room);
        let mut full = room.clone();
        full.crop[0] -= left as f32;
        full.canvas[0] += (left + right) as u32;
        let sheet = room_background(lib, &full)?;
        let floor = (room.extension_height as f32 * room.view_scale).round() as u32;
        Ok(Self {
            sheet: Arc::new(sheet),
            canvas: room.canvas,
            left,
            floor: floor.clamp(1, room.canvas[1]),
        })
    }
    pub fn gpu_frame(&self, pan: Pan, black: bool) -> crate::scene_gpu::Scene {
        crate::scene_gpu::Scene::new(
            self.canvas,
            self.sheet.clone(),
            (pan.dx + self.left) as u32,
            pan.dy,
            self.floor,
            black,
        )
    }
    pub fn frame(&self, pan: Pan) -> RgbaCanvas {
        let [width, height] = self.canvas;
        let mut rgba = Vec::with_capacity((width * height * 4) as usize);
        let x = (pan.dx + self.left) as u32;
        for row in 0..height {
            // Downward screen shake exposes a few rows above the room.
            let mut y = row.saturating_add_signed(pan.dy);
            if y >= height {
                y = height - self.floor + (y - height) % self.floor;
            }
            let start = ((y * self.sheet.width + x) * 4) as usize;
            rgba.extend_from_slice(&self.sheet.rgba[start..start + width as usize * 4]);
        }
        RgbaCanvas {
            width,
            height,
            rgba,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dnf_sim::world::{edge, lane};
    fn room() -> RoomScript {
        RoomScript {
            source_size: [1568, 600],
            view_scale: 1.59375,
            canvas: [1700, 956],
            crop: [365.97223, 0.],
            tile_origin_y: 80.,
            row_height: 120.,
            extension_height: 40,
            ..Default::default()
        }
    }
    fn project(trial: &mut Trial, x: f64) -> i32 {
        trial
            .pan(
                &room(),
                dnf_sim::Pose {
                    x,
                    y: 255.,
                    z: 0.,
                    dir: 1,
                },
            )
            .dx
    }

    #[test]
    fn opening_the_sky_tracks_the_cut_then_returns_to_the_normal_center() {
        use dnf_runtime::{Media, Scenario};
        let key = SkillKey::new(0, 1, 114);
        let media = Arc::new(Media::embedded().unwrap());
        for variant in [0, 1] {
            let mut s = Session::new(media.clone(), Scenario::new(key, variant).unwrap()).unwrap();
            let mut trial = Trial::default();
            for (ms, dx, dy) in [
                (500., -79, 8),
                (2700., 81, 8),
                (3250., 81, 88),
                (4550., -238, 88),
                (6200., -158, 0),
            ] {
                trial.play_to(&mut s, ms);
                assert_eq!(trial.session_pan(&room(), &s), Pan { dx, dy }, "{ms}");
                assert_eq!(trial.center, 663.);
                assert_eq!(
                    s.world().actor().pose.x,
                    if ms < 6000. { 713. } else { 613. }
                );
            }
            assert!(trial.begin(key, true, false));
            assert_eq!(project(&mut trial, 613.), TRIAL_PAN);
        }
    }

    #[test]
    fn recorded_initial_center_preserves_the_trial_band_and_resets_on_new_captures() {
        let key = SkillKey::new(14, 5, 312);
        let mut trial = Trial::default();
        assert!(trial.begin(key, true, false));
        // C25 initial pose x=653 with the camera left by 10 world units.
        trial.start_at(603.);
        assert_eq!(project(&mut trial, 653.), TRIAL_PAN - 16);
        assert_eq!(project(&mut trial, 623.), TRIAL_PAN - 16);
        assert_eq!(project(&mut trial, 693.), TRIAL_PAN + 48);
        assert!(trial.begin(key, true, true));
        assert_eq!(project(&mut trial, 613.), TRIAL_PAN + 48);
        assert!(trial.begin(key, true, false));
        assert_eq!(project(&mut trial, 613.), TRIAL_PAN);
    }

    #[test]
    fn trial_tracks_the_two_7142_sweeps_and_return_to_the_start() {
        for (end, expected) in [(756., -90), (753., -95)] {
            let mut trial = Trial::default();
            for x in [613., 652., 663.] {
                assert_eq!(project(&mut trial, x), -238);
            }
            assert_eq!(project(&mut trial, 670.), -227);
            assert_eq!(project(&mut trial, end), expected);
            assert_eq!(project(&mut trial, end - 100.), expected);
            assert_eq!(project(&mut trial, 613.), -158);
            assert_eq!(trial.center, 663.);
        }
    }

    #[test]
    fn swordman_trial_matches_the_7142_room_landmarks() {
        let mut trial = Trial::default();
        let key = SkillKey::new(0, 3, 8);
        // The rightward 7142 cast moved the sign from x=1009 to x=692.
        assert!(trial.begin(key, true, false));
        let home = project(&mut trial, 613.);
        assert_eq!(home, -238);
        assert_eq!(project(&mut trial, 662.), home);
        assert_eq!(project(&mut trial, 665.), home + 3);
        assert_eq!(project(&mut trial, 862.), home + 317);
        // The opposite cast hit the left wall and stopped scrolling.
        assert!(trial.begin(key, true, false));
        assert_eq!(project(&mut trial, 564.), home);
        let wall = project(&mut trial, 483.);
        assert!((home - wall - 128).abs() <= 1);
        assert_eq!(project(&mut trial, 365.), wall);

        // 0:1:109 rose to z=180 within the horizontal band.
        assert!(trial.begin(SkillKey::new(0, 1, 109), true, true));
        let airborne = dnf_sim::Pose {
            x: 658.,
            y: 255.,
            z: 180.,
            dir: 1,
        };
        assert_eq!(trial.pan(&room(), airborne), Pan { dx: home, dy: 0 });
    }

    #[test]
    fn trial_follows_both_directions_and_clamps_at_the_map_not_at_the_actor() {
        let mut trial = Trial::default();
        assert_eq!(project(&mut trial, 563.), -238);
        assert_eq!(project(&mut trial, 513.), -318);
        assert_eq!(project(&mut trial, 613.), -318);
        assert_eq!(project(&mut trial, 713.), -158);
        assert_eq!(project(&mut trial, 613.), -158);
        let [left, right] = margins(&room());
        for x in [196., 1371., 196.] {
            assert_eq!(project(&mut trial, x), if x < 613. { -left } else { right });
        }
        for y in [143., 255., 368.] {
            let p = dnf_sim::Pose {
                x: 613.,
                y,
                z: 400.,
                dir: -1,
            };
            let old = Pan::follow(&room(), entity_anchor(&room(), 613., y as f32, 0.));
            assert_eq!(trial.pan(&room(), p).dy, old.dy);
        }
    }

    #[test]
    fn only_consecutive_trials_of_the_same_branch_keep_the_center() {
        let mut trial = Trial::default();
        let start = SkillKey::new(1, 1, 5);
        assert!(trial.begin(start, true, true));
        assert_eq!(project(&mut trial, 613.), -238);
        project(&mut trial, 756.);
        assert!(trial.begin(SkillKey::new(1, 1, 15), true, true));
        assert_eq!(project(&mut trial, 613.), -158);
        assert!(trial.begin(start, true, false));
        assert_eq!(project(&mut trial, 613.), -238);
        for (key, enabled, follows) in [
            (SkillKey::new(1, 3, 8), true, true),
            (SkillKey::new(2, 3, 27), true, true),
            (SkillKey::new(1, 2, 5), true, true),
            (SkillKey::new(0, 1, 5), true, true),
            (start, false, false),
        ] {
            project(&mut trial, 756.);
            assert_eq!(trial.begin(key, enabled, true), follows);
            assert_eq!(trial.center, TRIAL_HOME);
            assert!(trial.begin(start, true, true));
            assert_eq!(trial.center, TRIAL_HOME);
        }
        assert_eq!(Pan::recorded(&room(), [-238, 0]).unwrap().dx, -238);
    }

    // Movement-only session with no sprite resources. By the last tick the
    // actor has returned to x=613 but the camera has crossed both edges.
    fn round_trip(right: bool) -> Session {
        use dnf_runtime::{Input, Media, Scenario};
        let doc = dnf_script::parse_document(
            r#"skill "0:3:8" schema 1 {
                source "camera test"
            }"#,
        )
        .unwrap();
        let skill = dnf_script::SkillScript::from_block(&doc.blocks[0]).unwrap();
        let key = skill.key;
        let mut scripts = ScriptSet::default();
        scripts.skills.insert(key, skill);
        let (a, b) = if right {
            ("right", "left")
        } else {
            ("left", "right")
        };
        let scenario = Scenario {
            key,
            options: serde_json::json!({"stepMs": 5., "updateSteps": [1, 2, 2]}),
            inputs: vec![
                Input::new(0., a, true),
                Input::new(800., a, false),
                Input::new(800., b, true),
                Input::new(1600., b, false),
            ],
            until: 1600.,
        };
        Session::new(Arc::new(Media::new(Arc::new(scripts))), scenario).unwrap()
    }

    #[test]
    fn sparse_capture_and_guided_seeks_preserve_prior_turns() {
        let mut ui = Interactive::default();
        for right in [true, false] {
            let expected = if right { -158 } else { -318 };
            let mut sparse = round_trip(right);
            let mut trial = Trial::default();
            trial.play_to(&mut sparse, 1600.);
            assert!((sparse.world().actor().pose.x - 613.).abs() < 1e-6);
            assert_eq!(trial.pan(&room(), sparse.world().actor().pose).dx, expected);
            let mut guided = round_trip(right);
            guided.play_to(1600.);
            assert_eq!(ui.pan(&room(), &guided, true, None).unwrap().dx, expected);
            assert_eq!(
                serde_json::to_value(sparse.report()).unwrap(),
                serde_json::to_value(guided.report()).unwrap()
            );
            guided.reset();
            guided.play_to(20.);
            assert_eq!(ui.pan(&room(), &guided, true, None).unwrap().dx, -238);
            guided.play_to(800.);
            ui.pan(&room(), &guided, true, None);
            guided.play_to(1600.);
            assert_eq!(ui.pan(&room(), &guided, true, None).unwrap().dx, expected);
        }
    }

    #[test]
    fn manual_motion_uses_the_live_pose_without_replaying_the_demo() {
        let mut session = round_trip(false);
        let mut ui = Interactive::default();
        for (key, expected) in [("right", -31), ("left", -158)] {
            session.input(key, true);
            session.advance(800.);
            session.input(key, false);
            assert_eq!(ui.pan(&room(), &session, false, None).unwrap().dx, expected);
        }
        session.reset();
        assert_eq!(ui.pan(&room(), &session, false, None).unwrap().dx, -238);
    }
    #[test]
    fn all_four_corners_keep_the_actor_on_screen_above_the_skill_bar() {
        let room = room();
        let mut last = 0.;
        for i in 0..=1190 {
            for y in [lane(-1.), 255., lane(1000.)] {
                let x = edge(190. + i as f64);
                let actor = entity_anchor(&room, x as f32, y as f32, 0.);
                let pan = Pan::follow(&room, actor);
                let [sx, sy] = pan.project(actor);
                assert!(
                    (280.0..=1420.).contains(&sx) && (500.0..=775.0).contains(&sy),
                    "{x} {y} -> {sx} {sy}"
                );
                let effect = pan.project([actor[0] - 29., actor[1] - 83.]);
                assert_eq!(effect, [sx - 29., sy - 83.]);
                if y == 255. {
                    if last != 0. {
                        assert!((sx - last).abs() <= 2.);
                    }
                    last = sx;
                }
            }
        }
        assert_eq!(
            Pan::follow(&room, entity_anchor(&room, 613., 255., 0.)),
            Pan::default()
        );
    }
    #[test]
    fn home_crop_is_unchanged_and_the_panorama_extends_to_both_walls() {
        let root = resource_root();
        if !have_test_packs(&root) {
            return;
        }
        let lib = test_library(&root);
        let scripts = ScriptSet::embedded_scene().unwrap();
        let room = scripts.room(DEFAULT_ROOM).unwrap();
        let wide = Backdrop::new(&lib, room).unwrap();
        let home = wide.frame(Pan::default());
        assert!(home == room_background(&lib, room).unwrap());
        for x in [196., 1371.] {
            let pan = Pan::follow(room, entity_anchor(room, x, 368., 0.));
            let moved = wide.frame(pan);
            assert_eq!(moved.rgba.len(), home.rgba.len());
            assert_ne!(pan.dx, 0);
            let [px, py] = pan.project([810., 560.]);
            let at = |x: u32, y: u32| ((y * home.width + x) * 4) as usize;
            let src = at(810, 560);
            let dest = at(px as u32, py as u32);
            assert_eq!(&moved.rgba[dest..dest + 80], &home.rgba[src..src + 80]);
        }
    }
}
