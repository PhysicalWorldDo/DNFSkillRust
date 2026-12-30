//! Read-only projection of the live world into the original training room.
use super::*;
pub(super) mod actor;
mod cache;
mod death;
pub(super) mod dojo;
mod dragon;
mod flash_cut;
mod frenzy;
mod hs1;
mod idle;
mod infighter;
mod meteor;
mod nen;
mod phantoms;
mod resident;
pub(super) mod roar;
mod rx;
mod spectrum;
#[cfg(test)]
mod tests;
use cache::Animations;
pub(super) use cache::SceneCache;
use dnf_runtime::{Session, convert_clip};
use dnf_sim::{
    Clip, Pose,
    world::{Gait, Track},
};
use resident::Resident;

struct StageView<'a> {
    scripts: &'a ScriptSet,
    animations: Animations,
    room: &'a RoomScript,
    costume: Option<&'a CharacterScript>,
    movement: Option<Pose>,
    sprites: Vec<SceneSprite<'a>>,
    rx_overlays: Vec<usize>,
    centered_x: Vec<std::ops::Range<usize>>,
    warning: Option<String>,
}
impl<'a> StageView<'a> {
    fn new(
        scripts: &'a ScriptSet,
        room: &'a RoomScript,
        costume: Option<&'a CharacterScript>,
    ) -> Self {
        Self {
            scripts,
            animations: Animations::default(),
            room,
            costume,
            movement: None,
            sprites: Vec::with_capacity(64),
            rx_overlays: Vec::new(),
            centered_x: Vec::new(),
            warning: None,
        }
    }

    fn sprite(
        &mut self,
        motion: &'a MotionScript,
        frame: u32,
        p: Pose,
        scale: f64,
        transform: Option<dnf_render::FrameTransform>,
    ) {
        if motion
            .frames
            .get(frame as usize)
            .is_none_or(|f| f.images.is_empty() || transform.map_or(f.alpha, |t| t.alpha) <= 0.)
        {
            return;
        }
        let anchor = entity_anchor(self.room, p.x as f32, p.y as f32, p.z as f32);
        self.sprites.push(
            SceneSprite {
                motion,
                frame_index: frame,
                transform,
                anchor,
                facing: p.dir,
                avatar: self.costume,
                scale: self.room.view_scale,
            }
            .with_object_scale(scale as f32),
        );
    }
    fn layer_sprite(&mut self, m: &'a MotionScript, s: Sample<'_>, angle_rad: f64) {
        let index = s.frame as usize;
        let Some(frame) = m.frames.get(index) else {
            return;
        };
        let transform = s.clock.frames.get(index).and_then(|cel| {
            dnf_render::FrameTransform::interpolate(
                m,
                index,
                s.ms - cel.start_ms,
                cel.duration_ms(),
                s.clock.looped,
            )
        });
        let transform = rx::opacity(m, s, transform);
        let transform = dnf_render::FrameTransform::with_added_angle(frame, transform, angle_rad);
        let index = self.sprites.len();
        self.sprite(m, s.frame, s.p, s.scale, transform);
        if self.sprites.len() > index && rx::is_overlay(m, s) {
            self.rx_overlays.push(index);
        }
    }
    /// Depth belongs to an effect root. Authored ANI child order stays
    /// local to its parent on both sides of the planted weapon.
    fn foreground(
        &mut self,
        draws: &[(i32, &Track, Option<&str>)],
        mut weapon: Option<SceneSprite<'a>>,
    ) {
        for &(depth, t, skip) in draws {
            if depth > 1 {
                self.sprites.extend(weapon.take());
            }
            self.track(t, skip);
        }
        self.sprites.extend(weapon);
    }

    fn track(&mut self, t: &Track, separate: Option<&str>) {
        if t.frame < 0 || t.hidden || t.scale <= 0. || t.draw_alpha == 0 {
            return;
        }
        let Some(m) = self.scripts.motion(&t.motion.clock.path) else {
            self.warning.get_or_insert_with(|| {
                format!("{} 缺少动作 {}", t.request().key, t.motion.clock.path)
            });
            return;
        };
        let mut p = t.pose;
        if t.request().key == SkillKey::new(1, 2, 124) && t.index == 2 {
            p.z = 0.;
        }
        let sample = Sample {
            clock: &t.motion.clock,
            ms: t.elapsed,
            frame: t.frame as u32,
            rate: t.rate,
            p,
            scale: t.scale,
            separate,
            rx: rx::source(t),
        };
        let first = self.sprites.len();
        // In 7142 the Infighter VP reach modifiers and the Crown Moonlight
        // slashes scale attached layers, never the actor or equipped costume.
        let key = t.request().key;
        let priest =
            (key.job, key.branch) == (14, 5) && m.id.starts_with("character/priest/atanimation/");
        let moon = key == SkillKey::new(0, 2, 77)
            && matches!(
                m.id.as_str(),
                "character/swordman/animation/moonlightslashdemoniccrownfirstslash_body.ani"
                    | "character/swordman/animation/moonlightslashdemoniccrownsecondslash_body.ani"
            );
        let root_scale = if t.origin.entity == 0 && (moon || priest) {
            1.
        } else {
            sample.scale
        };
        self.layers_with_root_scale(m, sample, 0, t.angle_rad, root_scale);
        // The red wash, dissolve and speed lines share the camera's X,
        // even while two passes overlap. Keep the cast's lane and facing.
        if t.request().key == SkillKey::new(0, 3, 345)
            && matches!(
                t.stage.motion.as_str(),
                "extreambloodattack2undercover_00"
                    | "extreambloodattack3undercover_00"
                    | "extreambloodattack4undercover_00"
                    | "extreambloodattack5undercover_00"
            )
        {
            self.centered_x.push(first..self.sprites.len());
        }
        let crimson = t.value("crimson") > 0.;
        let rotate_children = t.angle_rad != 0. && actor::imported(t.request().key);
        if t.draw_scale != [1.; 2]
            || t.draw_flip != [false; 2]
            || t.draw_alpha != 255
            || crimson
            || rotate_children
        {
            for sprite in &mut self.sprites[first..] {
                let root = std::ptr::eq(sprite.motion, m);
                let frame = &sprite.motion.frames[sprite.frame_index as usize];
                if !root && rotate_children {
                    sprite.transform = dnf_render::FrameTransform::with_added_angle(
                        frame,
                        sprite.transform,
                        t.angle_rad,
                    );
                }
                sprite.transform = dnf_render::FrameTransform::with_instance(
                    frame,
                    sprite.transform,
                    t.draw_scale,
                    if root { t.draw_flip } else { [false; 2] },
                    t.draw_alpha,
                    crimson,
                );
            }
        }
    }
    fn center_layers(&mut self) {
        for range in &self.centered_x {
            for sprite in &mut self.sprites[range.clone()] {
                sprite.anchor[0] = self.room.canvas[0] as f32 * 0.5;
            }
        }
    }
    fn layers(&mut self, m: &'a MotionScript, s: Sample<'_>, depth: u8) {
        // Static children have their own ANI rotations. Only a track root
        // receives the additional angle of its particular effect instance.
        self.layers_with_angle(m, s, depth, 0.);
    }
    fn layers_with_angle(&mut self, m: &'a MotionScript, s: Sample<'_>, depth: u8, angle_rad: f64) {
        self.layers_with_root_scale(m, s, depth, angle_rad, s.scale);
    }
    fn layers_with_root_scale(
        &mut self,
        m: &'a MotionScript,
        s: Sample<'_>,
        depth: u8,
        angle_rad: f64,
        root_scale: f64,
    ) {
        if depth >= 7 {
            return;
        }
        let root = Sample {
            scale: root_scale,
            ..s
        };
        // CREATE DRAW ONLY is instantiated by the world on its marker frame.
        // Static ALS children inherit the parent's clock and local pose.
        if m.layers.is_empty() {
            self.layer_sprite(m, root, angle_rad);
            return;
        }
        let order = self.animations.layer_order(m);
        let mut body = false;
        for &index in order.iter() {
            let layer = &m.layers[index];
            if layer.start_frame > s.frame as i32
                || s.separate.is_some_and(|n| layer.clip.contains(n))
            {
                continue;
            }
            if !body && layer.layer_id.unwrap_or(0) >= 0 {
                self.layer_sprite(m, root, angle_rad);
                body = true;
            }
            let Some(child) = self.scripts.motion(&layer.clip) else {
                self.warning
                    .get_or_insert_with(|| format!("{} 缺少子层 {}", m.id, layer.clip));
                continue;
            };
            let Some(start) = s.clock.frames.get(layer.start_frame as usize) else {
                continue;
            };
            let Some(clock) = self.animations.clock(child, s.rate) else {
                continue;
            };
            let mut ms = s.ms - start.start_ms;
            // AccelDrive.act sets frame zero's delay with APPLY LAYER
            // and APPLY AUTO LAYER. All 52 child ANIs share that blank
            // first cel. Keep their later frame lengths intact.
            if layer.start_frame == 0
                && m.id
                    == "passiveobject/character/priest/animation/acceldrive/atacceldrivefrontfinish_10.ani"
                && let Some(first) = clock.frames.first()
            {
                ms += (first.end_ms - start.end_ms).max(0.);
            }
            if clock.looped && clock.duration_ms > 0. {
                ms = ms.rem_euclid(clock.duration_ms);
            }
            // An attached ANI with a visible, positive-duration last cel holds
            // that cel until its owner changes animation (StageBoard.layers).
            let Some(now) = clock.frame_at(ms, false).or_else(|| {
                clock
                    .frames
                    .last()
                    .filter(|f| !clock.looped && ms >= clock.duration_ms && f.duration_ms() > 0.)
            }) else {
                continue;
            };
            let sub = Sample {
                clock: &clock,
                frame: now.frame as u32,
                ms,
                ..s
            };
            self.layers(child, sub, depth + 1);
        }
        if !body {
            self.layer_sprite(m, root, angle_rad);
        }
    }
    fn idle(&mut self, ms: f64, session: &'a Session) {
        let w = session.world();
        let a = w.actor();
        let key = w.selection().key;
        let Some(m) = ground_motion(session) else {
            self.warning
                .get_or_insert_with(|| format!("{key} 缺少地面动作 {:?}", a.gait));
            return;
        };
        let pose = self.movement.unwrap_or(a.pose);
        if nen::male_closed(w) {
            self.ground_layer(m, pose, ms, 1.);
        } else {
            self.ground_pose(key, m, pose, ms, Some(w));
        }
    }

    fn ground_layer(&mut self, m: &'a MotionScript, p: Pose, ms: f64, scale: f64) {
        self.timed_layer(m, p, ms, scale, true);
    }
    fn timed_layer(&mut self, m: &'a MotionScript, p: Pose, ms: f64, scale: f64, repeat: bool) {
        let Some(clock) = self.animations.clock(m, 1.) else {
            self.warning
                .get_or_insert_with(|| format!("{} 无有效帧时长", m.id));
            return;
        };
        let ms = if repeat {
            ms.max(0.).rem_euclid(clock.duration_ms)
        } else {
            ms
        };
        if let Some(f) = clock.frame_at(ms, false) {
            self.layers(
                m,
                Sample {
                    clock: &clock,
                    frame: f.frame as u32,
                    ms,
                    rate: 1.,
                    p,
                    scale,
                    separate: None,
                    rx: None,
                },
                0,
            );
        }
    }

    fn footsteps(&mut self, steps: &'a footsteps::Footsteps, now: f64) {
        for dust in &steps.0 {
            let m = &dust.motion;
            if let Some(f) = dust.clock.frame_at(now - dust.at, false) {
                self.sprite(m, f.frame as u32, dust.pose, dust.scale, None);
            }
        }
    }
}

/// C08 and K89 show the room through the first EndTransition cell. Attack B's
/// 21 source frames are already over, but the cast and its input lock last
/// until state_exit. Keep the independently timed foreground and HP writes.
pub(super) fn actor_motion_for_scene(w: &dnf_sim::world::World) -> Option<&Track> {
    w.active().filter(|t| {
        !(t.request().key == SkillKey::new(14, 5, 316)
            && t.elapsed >= t.motion.clock.duration_ms
            && t.marker(t.frame, "lock party player cutscene") == Some(&[0.][..]))
    })
}

// Sample on the worker with the renderer's own child clocks, visibility
// rules and separation markers. No texture lookups or GPU state are needed.
pub(super) fn visit_track_frames(session: &Session, mut visit: impl FnMut(&MotionScript, usize)) {
    let w = session.world();
    let room = RoomScript {
        view_scale: 1.,
        ..Default::default()
    };
    let mut view = StageView::new(&session.media().scripts, &room, None);
    if let Some(t) = actor_motion_for_scene(w) {
        view.track(t, None);
    }
    for e in w.effects() {
        view.track(&e.track, e.separate);
    }
    for o in w.objects().iter().filter(|o| !o.hidden) {
        view.track(&o.track, None);
    }
    for sprite in view.sprites {
        visit(sprite.motion, sprite.frame_index as usize);
    }
}

pub(super) fn ground_motion(session: &Session) -> Option<&MotionScript> {
    let w = session.world();
    let a = w.actor();
    if w.has("walkerRide") {
        let path = match a.gait {
            dnf_sim::world::Gait::Idle => "character/gunner/animation/atsowalkerastand_body.ani",
            dnf_sim::world::Gait::Walk => "character/gunner/animation/atsowalkerawalk_body.ani",
            dnf_sim::world::Gait::Run => "character/gunner/animation/atsowalkeradashloop_body.ani",
        };
        return session.media().scripts.motion(path);
    }
    actor::ground(
        session.media(),
        w.selection().key,
        a.gait,
        a.pose.z == 0. && w.targets().is_empty(),
        a.pose.z == 0. && w.has("thirst"),
    )
}

// The fixed 7142 bag has its support on the right in both the waiting and
// contact frames (1:1:12). Its physical facing defaults to -1. Keep that
// convention in the world and respect explicit directions in custom trials.
fn sandbag_pose(
    scene: &dnf_runtime::Scenario,
    index: usize,
    target: &dnf_sim::world::Target,
) -> Pose {
    let mut pose = target.pose;
    if target.fixed
        && !target.is_skasa_training()
        && !target.is_king_nugol()
        && matches!(target.mode.as_str(), "bag" | "lock")
        && !actor::imported(scene.key)
        && !scene.options["targets"][index]["dir"].is_number()
    {
        pose.dir = 1;
    }
    pose
}

#[derive(Clone, Copy)]
struct Sample<'a> {
    clock: &'a Clip,
    ms: f64,
    frame: u32,
    rate: f64,
    p: Pose,
    scale: f64,
    separate: Option<&'a str>,
    rx: Option<rx::Source>,
}

/// Retry on a fresh canvas after the batch failed. A missing weapon cel can
/// precede the skin in the costume order, so retry each part independently.
/// Keep static images in a multi-image frame from being composited twice.
fn draw_available(canvas: &mut RgbaCanvas, library: &ResourceLibrary, sprites: &[SceneSprite<'_>]) {
    for sprite in sprites {
        if let Some(costume) = sprite.avatar
            && let Some(frame) = sprite.motion.frames.get(sprite.frame_index as usize)
            && let [body] = frame.images.as_slice()
            && body.path.contains('%')
        {
            let mut part = CharacterScript {
                job: costume.job,
                body_pattern: costume.body_pattern.clone(),
                layers: Vec::with_capacity(1),
                ..Default::default()
            };
            for layer in &costume.layers {
                part.layers.push(layer.clone());
                let single = SceneSprite {
                    avatar: Some(&part),
                    ..*sprite
                };
                let _ = draw_sprites(canvas, library, &[single]);
                part.layers.clear();
            }
        } else {
            let _ = draw_sprites(canvas, library, std::slice::from_ref(sprite));
        }
    }
}

/// Only valid within one recording of one loaded session. Compare the full
/// ordered draw list, including transforms, rather than a frame number or hash.
#[derive(PartialEq)]
struct SpriteState {
    motion: String,
    avatar: Option<String>,
    frame: u32,
    transform: Option<dnf_render::FrameTransform>,
    anchor: [f32; 2],
    facing: i32,
    scale: f32,
}

#[derive(Default)]
pub(super) struct RecordedScene {
    pan: Option<camera::Pan>,
    sprites: Vec<SpriteState>,
    rx_overlays: Vec<usize>,
}

impl RecordedScene {
    fn unchanged(&mut self, pan: camera::Pan, scene: &StageView<'_>) -> bool {
        let next = scene
            .sprites
            .iter()
            .map(|s| SpriteState {
                motion: s.motion.id.clone(),
                avatar: s.avatar.map(|a| a.id.clone()),
                frame: s.frame_index,
                transform: s.transform,
                anchor: s.anchor,
                facing: s.facing,
                scale: s.scale,
            })
            .collect::<Vec<_>>();
        let same =
            self.pan == Some(pan) && next == self.sprites && self.rx_overlays == scene.rx_overlays;
        self.rx_overlays.clone_from(&scene.rx_overlays);
        self.pan = Some(pan);
        self.sprites = next;
        same
    }
}

impl LabApp {
    pub(super) fn refresh_session(&mut self) {
        let movement = if self.gpu_scene.is_some() && self.screenshot_path.is_none() {
            self.practice.display_pose()
        } else {
            None
        };
        let pan = self.trial_camera.pan(
            &self.room,
            &self.practice.session,
            self.practice.guided,
            movement,
        );
        self.draw_view(pan, None, movement, true);
    }

    pub(super) fn draw_recorded(
        &mut self,
        recorded_camera: Option<camera::Pan>,
        cache: Option<&mut RecordedScene>,
    ) {
        self.draw_view(recorded_camera, cache, None, false);
    }

    fn draw_view(
        &mut self,
        recorded_camera: Option<camera::Pan>,
        cache: Option<&mut RecordedScene>,
        movement: Option<Pose>,
        interactive: bool,
    ) {
        let game = &self.practice;
        let w = game.session.world();
        let a = w.actor();
        let displayed = movement.unwrap_or(a.pose);
        let scripts = &game.session.media().scripts;
        let room_time = self.room_time_ms();
        let key = w.selection().key;
        let costume = actor::costume(scripts, key, &a.weapon);
        self.scene_cache.bind(scripts, &self.resources);
        let mut scene = StageView::new(scripts, &self.room, costume);
        scene.movement = movement;
        scene.animations = std::mem::take(&mut self.scene_cache.animations);
        if costume.is_none() {
            scene.warning = Some(format!("{key} 缺少角色装扮 {}", a.weapon));
        }
        let mut view = death::View::sample(w);
        // CN caster-side awakening ANIs carry hideMapObject / hideObject
        // markers. Suppress room draws, never the underlying contact targets.
        let cut_in = infighter::CutIn::sample(w);
        if cut_in.hide_room {
            view.black = 255;
        }
        let (shade, flash) = flash_cut::room(w);
        view.black = view.black.max(meteor::shade(w)).max(shade);
        let landing_flash = meteor::landing_flash(w).max(flash);
        let blade_room = phantoms::room(w);
        let decorations = self.room_npcs.for_skill(key);
        let mut room_npcs = Vec::new();
        let mut fading_npcs = Vec::new();
        match view.black {
            0 if cut_in.fade_room => self.push_room_npcs(decorations, &mut room_npcs, room_time),
            0 if landing_flash == 0 && !blade_room.active() => {
                self.push_room_npcs(decorations, &mut scene.sprites, room_time)
            }
            255 => {}
            _ => self.push_room_npcs(decorations, &mut fading_npcs, room_time),
        }
        let weapon = if cut_in.hide_room {
            None
        } else {
            scene.infighter_weapon(&game.session)
        };
        let idle = self.target_idle_frame(room_time);
        let mut draws = Vec::with_capacity(w.effects().len() + w.objects().len());
        for o in w.objects().iter().filter(|o| !o.hidden) {
            draws.push((o.depth, &o.track, None));
        }
        for e in w.effects() {
            draws.push((e.depth, &e.track, e.separate));
        }
        draws.sort_by_key(|(depth, t, _)| (*depth, t.origin.entity));
        let split = draws.partition_point(|(d, ..)| *d < 0);
        for &(_, t, skip) in &draws[..split] {
            scene.track(t, skip);
        }
        let mut targets: Vec<_> = w
            .targets()
            .iter()
            .enumerate()
            .filter(|(_, t)| !cut_in.hide_targets && t.hp > 0)
            .map(|(i, t)| {
                let burst = t
                    .last_contact
                    .filter(|(_, source)| {
                        // The grab check and Fake Twist's feint only test
                        // contact. Their real strikes own the hit ANI.
                        !t.has_hit_effect
                            && source.key != SkillKey::new(14, 5, 291)
                            && source.key != SkillKey::new(14, 5, 298)
                            && !meteor::own_impact(*source)
                    })
                    .map(|(time, _)| time);
                (sandbag_pose(game.session.scene(), i, t), burst, t)
            })
            .collect();
        targets.sort_by(|(p, ..), (q, ..)| p.y.total_cmp(&q.y));
        let hit_anchor = targets
            .iter()
            .filter_map(|&(pose, contact, _)| contact.map(|time| (time, pose)))
            .max_by(|a, b| a.0.total_cmp(&b.0));
        let behind = if view.white > 0 {
            0
        } else {
            targets.partition_point(|(p, ..)| p.y <= displayed.y)
        };
        for &(pose, _, target) in &targets[..behind] {
            scene.trial_target(w, target, pose, &self.target, idle, room_time);
        }
        scene.footsteps(&game.footsteps, w.now());
        scene.draw_spectrum(&game.session);
        scene.infighter_copy(&game.session, &self.target, idle);
        scene.draw_actor(&game.session);
        let start = scene.sprites.len();
        for &(pose, _, target) in &targets[behind..] {
            scene.trial_target(w, target, pose, &self.target, idle, room_time);
        }
        let mut lit_targets = if view.white > 0 {
            scene.sprites.split_off(start)
        } else {
            Vec::new()
        };
        scene.foreground(&draws[split..], weapon);
        let pan = recorded_camera.unwrap_or_else(|| {
            camera::Pan::follow(
                &self.room,
                entity_anchor(&self.room, displayed.x as f32, displayed.y as f32, 0.),
            )
        });
        let pan = pan.shaken(&self.room, meteor::camera_shake(w));
        for sprite in room_npcs.iter_mut().chain(&mut fading_npcs) {
            sprite.anchor = pan.project(sprite.anchor);
        }
        let project = |anchor| {
            view.project(
                pan.project(anchor),
                self.room.canvas[0] as f32 * 0.5,
                self.room.view_scale,
                a.pose.dir,
            )
        };
        let actor_anchor = project(entity_anchor(
            &self.room,
            displayed.x as f32,
            displayed.y as f32,
            0.,
        ));
        for sprite in scene.sprites.iter_mut().chain(&mut lit_targets) {
            sprite.anchor = project(sprite.anchor);
            sprite.scale *= view.zoom();
            if let Some(focus) = &cut_in.focus {
                focus.project(sprite, actor_anchor, &self.room);
            }
        }
        scene.center_layers();
        let mut damage_sprites = game.damage.sprites(
            w,
            |x, y, z| project(entity_anchor(&self.room, x, y, z)),
            self.room.view_scale * view.zoom(),
            self.room.canvas,
        );
        if (key.job, key.branch) == (14, 5) {
            scene.infighter_end_cover(&mut damage_sprites);
        }
        let gauge = match self
            .scene_cache
            .gauge
            .render(w, &self.resources, self.room.canvas)
        {
            Ok(gauge) => gauge,
            Err(err) => {
                scene.warning.get_or_insert_with(|| err.to_string());
                None
            }
        };
        let mut edges = scene.infighter_screen(w);
        edges.extend(scene.infighter_emblem(w, actor_anchor));
        let meter_layers = scene.infighter_meter_layers(w);
        let portrait = scene.infighter_portrait(w);
        self.scene_cache.animations = std::mem::take(&mut scene.animations);
        let spirit = match self.scene_cache.spirit.backdrop(
            w,
            &self.resources,
            self.room.canvas,
            actor_anchor[0],
        ) {
            Ok(panel) => panel,
            Err(err) => {
                scene.warning.get_or_insert_with(|| err.to_string());
                None
            }
        };
        if let Some(previous) = cache {
            if gauge.is_some()
                || spirit.is_some()
                || portrait.is_some()
                || !damage_sprites.is_empty()
                || view != death::View::default()
                || blade_room.active()
                || landing_flash != 0
                || scene.warning.is_some()
                || self.scene_warning.is_some()
                || hit_anchor.is_some_and(|(time, _)| w.now() - time < 170.)
                || w.screen_flashes(false).next().is_some()
                || w.screen_flashes(true).next().is_some()
            {
                previous.pan = None;
            } else if previous.unchanged(pan, &scene) {
                return;
            }
        }
        let hit = hit_anchor
            .filter(|(time, _)| w.now() - time < 170.)
            .map(|(time, p)| {
                let center = entity_anchor(&self.room, p.x as f32, p.y as f32, p.z as f32 + 76.);
                (
                    project(center),
                    (w.now() - time) as f32,
                    self.room.view_scale * view.zoom(),
                )
            });
        if self.gpu_enabled {
            // Resolve the same batches, in the same order as the reference
            // below. On missing media discard the whole plan and let the
            // reference handle partial costumes, diagnostics and retry.
            let plan = || -> Result<_, dnf_render::RenderError> {
                let mut frame = self.background.gpu_frame(pan, view.black == 255);
                frame.sprites(&self.resources, &room_npcs, &[])?;
                for (color, blend) in w.screen_flashes(false) {
                    frame.wash(color, blend);
                }
                frame.sprites(&self.resources, &fading_npcs, &[])?;
                if (1..255).contains(&view.black) {
                    frame.wash([0, 0, 0, view.black], dnf_script::BlendMode::Normal);
                }
                if landing_flash != 0 {
                    frame.wash(
                        [255, 255, 255, landing_flash],
                        dnf_script::BlendMode::Normal,
                    );
                }
                blade_room.paint(|color, blend| frame.wash(color, blend));
                if let Some(panel) = &spirit {
                    frame.overlay(panel);
                }
                frame.sprites(&self.resources, &scene.sprites, &scene.rx_overlays)?;
                frame.wash([255, 255, 255, view.white], dnf_script::BlendMode::Additive);
                frame.sprites(&self.resources, &lit_targets, &[])?;
                frame.sprites(&self.resources, &damage_sprites, &[])?;
                if let Some((center, age, scale)) = hit {
                    frame.burst(center, age, scale);
                }
                for (color, blend) in w.screen_flashes(true) {
                    frame.wash(color, blend);
                }
                frame.sprites(&self.resources, &edges, &[])?;
                if let Some(gauge) = &gauge {
                    frame.overlay_pixels(gauge.samples());
                    frame.sprites(&self.resources, &meter_layers, &[])?;
                }
                frame.sprites(&self.resources, portrait.as_slice(), &[])?;
                Ok(frame)
            };
            if let Ok(frame) = plan()
                && frame.supported()
            {
                self.scene_warning = scene.warning;
                // Poll input at display cadence but only upload and composite
                // changed work. Recording retains its explicit reuse policy.
                if !interactive
                    || !self
                        .gpu_scene
                        .as_ref()
                        .is_some_and(|old| old.same_as(&frame))
                {
                    self.gpu_scene = Some(Arc::new(frame));
                    self.preview_generation = self.preview_generation.wrapping_add(1).max(1);
                }
                self.error = None;
                return;
            }
        }
        let background = || {
            if view.black == 255 {
                RgbaCanvas::new(self.room.canvas[0], self.room.canvas[1], [0, 0, 0, 255])
            } else {
                self.background.frame(pan)
            }
        };
        let draw = |canvas: &mut RgbaCanvas, retry| {
            let batch = |canvas: &mut RgbaCanvas, sprites: &[SceneSprite<'_>]| {
                if !sprites.is_empty() {
                    if retry {
                        draw_available(canvas, &self.resources, sprites);
                    } else {
                        draw_sprites(canvas, &self.resources, sprites)?;
                    }
                }
                Ok::<_, dnf_render::RenderError>(())
            };
            batch(canvas, &room_npcs)?;
            for (color, blend) in w.screen_flashes(false) {
                canvas.wash(color, blend);
            }
            batch(canvas, &fading_npcs)?;
            view.darken(canvas);
            if landing_flash != 0 {
                canvas.wash(
                    [255, 255, 255, landing_flash],
                    dnf_script::BlendMode::Normal,
                );
            }
            blade_room.paint(|color, blend| canvas.wash(color, blend));
            if let Some(panel) = &spirit {
                panel.paint(canvas);
            }
            rx::draw(canvas, &self.resources, &scene, retry)?;
            view.brighten(canvas);
            batch(canvas, &lit_targets)?;
            batch(canvas, &damage_sprites)
        };
        let mut canvas = background();
        let warning = draw(&mut canvas, false).err();
        if let Some(e) = &warning {
            if std::env::var_os("DNF_LAB_TRACE").is_some() {
                eprintln!("draw error {e}");
            }
            canvas = background();
            let _ = draw(&mut canvas, true);
        }
        if let Some((center, age, scale)) = hit {
            dnf_render::draw_hit_burst(&mut canvas, center, age, scale);
        }
        for (color, blend) in w.screen_flashes(true) {
            canvas.wash(color, blend);
        }
        if let Err(err) = draw_sprites(&mut canvas, &self.resources, &edges) {
            scene.warning.get_or_insert_with(|| err.to_string());
        }
        if let Some(gauge) = &gauge {
            gauge.paint(&mut canvas);
            if let Err(err) = draw_sprites(&mut canvas, &self.resources, &meter_layers) {
                scene.warning.get_or_insert_with(|| err.to_string());
            }
        }
        if let Err(err) = draw_sprites(&mut canvas, &self.resources, portrait.as_slice()) {
            scene.warning.get_or_insert_with(|| err.to_string());
        }
        self.scene_warning = scene
            .warning
            .or_else(|| warning.map(|error| error.to_string()));
        self.set_preview(Ok(canvas));
    }
}
