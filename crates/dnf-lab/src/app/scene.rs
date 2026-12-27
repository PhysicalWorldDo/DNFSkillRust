//! Read-only projection of the live world into the original training room.
use super::*;
mod actor;
mod death;
mod dragon;
mod flash_cut;
mod frenzy;
mod hs1;
mod idle;
mod meteor;
mod nen;
mod phantoms;
mod resident;
pub(super) mod roar;
mod rx;
mod spectrum;
#[cfg(test)]
mod tests;
use dnf_runtime::{Session, convert_clip};
use dnf_sim::{
    Clip, Pose,
    world::{Gait, Track},
};
use resident::Resident;

struct StageView<'a> {
    scripts: &'a ScriptSet,
    room: &'a RoomScript,
    costume: Option<&'a CharacterScript>,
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
            room,
            costume,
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
        // 7142 draws the Crown Moonlight actor at unit scale in both poses.
        // Attached slashes in the same update retain the skill's scale.
        let root_scale = if t.request().key == SkillKey::new(0, 2, 77)
            && t.origin.entity == 0
            && matches!(
                m.id.as_str(),
                "character/swordman/animation/moonlightslashdemoniccrownfirstslash_body.ani"
                    | "character/swordman/animation/moonlightslashdemoniccrownsecondslash_body.ani"
            ) {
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
        let mut layers: Vec<_> = m
            .layers
            .iter()
            .filter(|l| {
                l.start_frame >= 0
                    && l.start_frame <= s.frame as i32
                    && !l.kind.contains("create-draw-only")
                    && !s.separate.is_some_and(|n| l.clip.contains(n))
            })
            .collect();
        layers.sort_by_key(|l| (l.layer_id.unwrap_or(0), l.order));
        let mut body = false;
        for layer in layers {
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
            let Some(clock) = convert_clip(child, s.rate) else {
                continue;
            };
            let mut ms = s.ms - start.start_ms;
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
        if nen::male_closed(w) {
            self.ground_layer(m, a.pose, ms, 1.);
        } else {
            self.ground_pose(key, m, a.pose, ms, Some(w));
        }
    }

    fn ground_layer(&mut self, m: &'a MotionScript, p: Pose, ms: f64, scale: f64) {
        self.timed_layer(m, p, ms, scale, true);
    }
    fn timed_layer(&mut self, m: &'a MotionScript, p: Pose, ms: f64, scale: f64, repeat: bool) {
        let Some(clock) = convert_clip(m, 1.) else {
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
            if let Some(clock) = convert_clip(m, 1.)
                && let Some(f) = clock.frame_at(now - dust.at, false)
            {
                self.sprite(m, f.frame as u32, dust.pose, dust.scale, None);
            }
        }
    }
}

pub(super) fn ground_motion(session: &Session) -> Option<&MotionScript> {
    let w = session.world();
    let a = w.actor();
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
        let pan = self
            .trial_camera
            .pan(&self.room, &self.practice.session, self.practice.guided);
        self.draw_recorded(pan, None);
    }

    pub(super) fn draw_recorded(
        &mut self,
        recorded_camera: Option<camera::Pan>,
        cache: Option<&mut RecordedScene>,
    ) {
        let game = &self.practice;
        let w = game.session.world();
        let a = w.actor();
        let scripts = &game.session.media().scripts;
        let room_time = self.room_time_ms();
        let key = w.selection().key;
        let costume = actor::costume(scripts, key, &a.weapon);
        let mut scene = StageView::new(scripts, &self.room, costume);
        if costume.is_none() {
            scene.warning = Some(format!("{key} 缺少角色装扮 {}", a.weapon));
        }
        let mut view = death::View::sample(w);
        let (shade, flash) = flash_cut::room(w);
        view.black = view.black.max(meteor::shade(w)).max(shade);
        let landing_flash = meteor::landing_flash(w).max(flash);
        let blade_room = phantoms::room(w);
        let mut fading_npcs = Vec::new();
        match view.black {
            0 if landing_flash == 0 && !blade_room.active() => {
                self.push_room_npcs(&mut scene.sprites, room_time)
            }
            255 => {}
            _ => self.push_room_npcs(&mut fading_npcs, room_time),
        }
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
            .filter(|(_, t)| t.hp > 0)
            .map(|(i, t)| {
                let burst = t
                    .last_contact
                    .filter(|(_, source)| !meteor::own_impact(*source))
                    .map(|(time, _)| time);
                (sandbag_pose(game.session.scene(), i, t), burst)
            })
            .collect();
        targets.sort_by(|(p, _), (q, _)| p.y.total_cmp(&q.y));
        let hit_anchor = targets
            .iter()
            .filter_map(|&(pose, contact)| contact.map(|time| (time, pose)))
            .max_by(|a, b| a.0.total_cmp(&b.0));
        let behind = if view.white > 0 {
            0
        } else {
            targets.partition_point(|(p, _)| p.y <= a.pose.y)
        };
        for &(pose, _) in &targets[..behind] {
            scene.sprite(&self.target, idle, pose, 1., None);
        }
        scene.footsteps(&game.footsteps, w.now());
        scene.draw_spectrum(&game.session);
        scene.draw_actor(&game.session);
        let start = scene.sprites.len();
        for &(pose, _) in &targets[behind..] {
            scene.sprite(&self.target, idle, pose, 1., None);
        }
        let mut lit_targets = if view.white > 0 {
            scene.sprites.split_off(start)
        } else {
            Vec::new()
        };
        for &(_, t, skip) in &draws[split..] {
            scene.track(t, skip);
        }
        let pan = recorded_camera.unwrap_or_else(|| {
            camera::Pan::follow(
                &self.room,
                entity_anchor(&self.room, a.pose.x as f32, a.pose.y as f32, 0.),
            )
        });
        let pan = pan.shaken(&self.room, meteor::camera_shake(w));
        for sprite in &mut fading_npcs {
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
        for sprite in scene.sprites.iter_mut().chain(&mut lit_targets) {
            sprite.anchor = project(sprite.anchor);
            sprite.scale *= view.zoom();
        }
        scene.center_layers();
        if let Some(previous) = cache {
            if view != death::View::default()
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
                frame.sprites(&self.resources, &scene.sprites, &scene.rx_overlays)?;
                frame.wash([255, 255, 255, view.white], dnf_script::BlendMode::Additive);
                frame.sprites(&self.resources, &lit_targets, &[])?;
                if let Some((center, age, scale)) = hit {
                    frame.burst(center, age, scale);
                }
                for (color, blend) in w.screen_flashes(true) {
                    frame.wash(color, blend);
                }
                Ok(frame)
            };
            if let Ok(frame) = plan()
                && frame.supported()
            {
                self.scene_warning = scene.warning;
                self.gpu_scene = Some(Arc::new(frame));
                self.preview_generation = self.preview_generation.wrapping_add(1).max(1);
                self.error = None;
                return;
            }
        }
        let background = || {
            let mut canvas = if view.black == 255 {
                RgbaCanvas::new(PREVIEW_WIDTH, PREVIEW_HEIGHT, [0, 0, 0, 255])
            } else {
                self.background.frame(pan)
            };
            for (color, blend) in w.screen_flashes(false) {
                canvas.wash(color, blend);
            }
            canvas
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
            batch(canvas, &fading_npcs)?;
            view.darken(canvas);
            if landing_flash != 0 {
                canvas.wash(
                    [255, 255, 255, landing_flash],
                    dnf_script::BlendMode::Normal,
                );
            }
            blade_room.paint(|color, blend| canvas.wash(color, blend));
            rx::draw(canvas, &self.resources, &scene, retry)?;
            view.brighten(canvas);
            batch(canvas, &lit_targets)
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
        self.scene_warning = scene
            .warning
            .or_else(|| warning.map(|error| error.to_string()));
        self.set_preview(Ok(canvas));
    }
}
