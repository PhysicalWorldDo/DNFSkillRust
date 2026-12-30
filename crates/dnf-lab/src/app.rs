mod camera;
mod capture;
mod commands;
mod footsteps;
mod hud;
mod keybind;
mod menu;
mod pack_settings;
mod pack_ui;
mod practice;
mod scene;
mod shortcuts;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use dnf_assets::library::{PackDirs, ResourceLibrary};
use dnf_assets::pack_settings::resource_root;
use dnf_audio::AudioEngine;
use dnf_render::{RgbaCanvas, SceneSprite, draw_sprites, room_background};
use dnf_script::{CharacterScript, MotionScript, RoomScript, ScriptSet};
use dnf_sim::{FrameClock, TICKS_PER_MS, ms_to_ticks, ticks_to_ms};
use dnf_skills::{
    BLOOD_SWORD_KEY, BloodSwordTrial, CaseSchema, SkillKey, SkillKind, SkillRecord,
    six_profession_catalog,
};
use eframe::egui;
pub use pack_ui::Desktop;

use crate::scene_gpu::{PreviewCallback, PreviewGpu};

/// Replace a single settings file only after its complete contents are durable.
fn write_settings(path: &std::path::Path, value: &impl serde::Serialize) -> Result<()> {
    use std::{fs, io::Write};
    let data = serde_json::to_vec_pretty(value)?;
    let tmp = path.with_extension(format!("tmp-{}", std::process::id()));
    let mut file = fs::File::create_new(&tmp)?;
    let result = (|| -> std::io::Result<()> {
        file.write_all(&data)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&tmp, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result.map_err(Into::into)
}

const PREVIEW_WIDTH: u32 = 1700;
const PREVIEW_HEIGHT: u32 = 956;
const BACKGROUND: [u8; 4] = [18, 16, 20, 255];
const DEFAULT_CHARACTER: &str = "berserker.training.heavy";
const DEFAULT_ROOM: &str = "poongjin.training.center";
const SANDBAG_STAY: &str = "monster/poongjintrainingroom/sandbag/animation/stay.ani";
const PLAYER_IDLE: &str = "character/swordman/animation/stay.ani";
const SANDBAG_IDLE_FRAME_MS: f64 = 80.0;
const DEFAULT_BROWSER_MOTION: &str = "character/swordman/animation/bloodswordcharge.ani";
const DEFAULT_BROWSER_FRAME: u32 = 6;
const ACTOR_WORLD: [f32; 2] = [770.0, 265.0];
const OBJECT_FORWARD: f32 = 170.0;
const OBJECT_HEIGHT: f32 = 60.0;
const TRIAL_STEP: Duration = Duration::from_micros(19_500);
const TRIAL_END_MS: f32 = 900.0;

fn room_anchor(room: &RoomScript, world_x: f32, world_y: f32) -> [f32; 2] {
    [
        world_x * room.view_scale - room.crop[0],
        world_y * room.view_scale - room.crop[1],
    ]
}

/// arad-forge tile_preview/backdrop.rs:211: world-anchored map placements use
///     scene.origin.y + map_y - z + ROW_HEIGHT + ANI pose offset
/// The room script stores the fitted tile origin and the fixed row height.
fn entity_anchor(room: &RoomScript, world_x: f32, world_y: f32, z: f32) -> [f32; 2] {
    room_anchor(
        room,
        world_x,
        world_y + room.tile_origin_y + room.row_height - z,
    )
}

struct RoomNpc {
    motion: MotionScript,
    anchor: [f32; 2],
    clock: FrameClock,
}

fn room_npc_frame(npc: &RoomNpc, now_ms: f64) -> u32 {
    let duration_ms = ticks_to_ms(npc.clock.duration());
    if duration_ms <= 0.0 {
        return 0;
    }
    let local = ms_to_ticks(now_ms.rem_euclid(duration_ms));
    npc.clock.frame_at(local).unwrap_or(0) as u32
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ViewMode {
    Practice,
    Trial,
    Browser,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CatalogKindFilter {
    All,
    Active,
    Passive,
}

impl CatalogKindFilter {
    const fn label(self) -> &'static str {
        match self {
            Self::All => "全部",
            Self::Active => "主动",
            Self::Passive => "被动",
        }
    }

    const fn accepts(self, kind: SkillKind) -> bool {
        match self {
            Self::All => true,
            Self::Active => matches!(kind, SkillKind::Active),
            Self::Passive => matches!(kind, SkillKind::Passive),
        }
    }
}

#[cfg(test)]
fn have_test_packs(root: &std::path::Path) -> bool {
    let dirs = PackDirs::defaults(root);
    dirs.images.is_dir() && dirs.sounds.is_dir()
}

#[cfg(test)]
fn test_library(root: &std::path::Path) -> ResourceLibrary {
    ResourceLibrary::open_embedded(&PackDirs::defaults(root)).unwrap()
}

pub struct LabApp {
    practice: practice::Practice,
    trial_camera: camera::Interactive,
    icons: hud::Icons,
    shortcuts: shortcuts::Shortcuts,
    key_path: PathBuf,
    key_editor: Option<keybind::Editor>,
    layout_path: Option<PathBuf>,
    layout_warning: Option<String>,
    book: menu::Book,
    resources: Arc<ResourceLibrary>,
    edit_packs: bool,
    scripts: ScriptSet,
    character: CharacterScript,
    room: RoomScript,
    target: MotionScript,
    idle_motion: MotionScript,
    idle_clock: FrameClock,
    room_npcs: scene::dojo::Decorations,
    room_started: Instant,
    room_time_offset_ms: f64,
    freeze_room_clock: bool,
    npc_frames: Vec<u32>,
    target_frame: u32,
    motions: Vec<String>,
    view_mode: ViewMode,

    selected_motion: String,
    frame_index: u32,
    playing: bool,
    last_advance: Instant,

    trial: BloodSwordTrial,
    target_x: f32,
    variant: u8,
    initial_hp: f32,
    still: bool,
    audio: Option<AudioEngine>,
    sound_cursor: usize,
    trial_playing: bool,
    trial_last_wall: Instant,
    trial_accumulator: Duration,

    preview: Arc<RgbaCanvas>,
    gpu_enabled: bool,
    gpu_scene: Option<Arc<crate::scene_gpu::Scene>>,
    preview_generation: u64,
    error: Option<String>,
    background: camera::Backdrop,
    scene_cache: scene::SceneCache,
    show_debug: bool,
    show_catalog: bool,
    screenshot_path: Option<PathBuf>,
    screenshot_requested: bool,
    scene_warning: Option<String>,
}

impl LabApp {
    fn setup(cc: &eframe::CreationContext<'_>) -> Result<bool> {
        let render_state = cc
            .wgpu_render_state
            .as_ref()
            .context("eframe 没有创建 wgpu 渲染状态")?;
        let gpu = PreviewGpu::new(render_state, PREVIEW_WIDTH, PREVIEW_HEIGHT);
        let enabled = gpu.has_compositor();
        render_state.renderer.write().callback_resources.insert(gpu);
        cc.egui_ctx.set_theme(egui::Theme::Dark);
        cc.egui_ctx.set_visuals(egui::Visuals::dark());
        cc.egui_ctx.options_mut(|o| {
            o.quit_shortcuts.clear();
            o.zoom_with_keyboard = false;
        });
        install_cjk_font(&cc.egui_ctx);
        if std::env::var_os("DNF_LAB_SCREENSHOT").is_some() {
            cc.egui_ctx.global_style_mut(|s| s.animation_time = 0.);
        }
        Ok(enabled)
    }

    fn load(headless: bool, gpu_enabled: bool) -> Result<Self> {
        let dirs = dnf_assets::pack_settings::configured()?;
        Self::load_with_dirs(headless, gpu_enabled, &dirs)
    }

    fn load_with_dirs(headless: bool, gpu_enabled: bool, dirs: &PackDirs) -> Result<Self> {
        Self::load_canvas(headless, gpu_enabled, dirs, [PREVIEW_WIDTH, PREVIEW_HEIGHT])
    }

    fn load_canvas(
        headless: bool,
        gpu_enabled: bool,
        dirs: &PackDirs,
        canvas: [u32; 2],
    ) -> Result<Self> {
        let resources = Arc::new(ResourceLibrary::open_embedded(dirs)?);
        let scripts = ScriptSet::embedded_scene().context("读取内嵌场景脚本")?;
        anyhow::ensure!(!scripts.motions.is_empty(), "没有可显示的动作脚本");
        let character_id =
            std::env::var("DNF_LAB_CHARACTER").unwrap_or_else(|_| DEFAULT_CHARACTER.to_string());
        let character = scripts
            .character(&character_id)
            .cloned()
            .with_context(|| format!("找不到角色脚本 {character_id}"))?;
        let mut room = scripts
            .room(DEFAULT_ROOM)
            .cloned()
            .with_context(|| format!("找不到房间脚本 {DEFAULT_ROOM}"))?;
        anyhow::ensure!(
            room.canvas == [PREVIEW_WIDTH, PREVIEW_HEIGHT],
            "房间画布 {:?} 与预览 {}×{} 不一致",
            room.canvas,
            PREVIEW_WIDTH,
            PREVIEW_HEIGHT
        );
        // Project the source map, NPC placements and all sprite layers onto
        // the chosen canvas. No resizing of already composed screenshots.
        let ratio = canvas[0] as f32 / room.canvas[0] as f32;
        room.canvas = canvas;
        room.view_scale *= ratio;
        room.crop = room.crop.map(|v| v * ratio);
        let target = scripts
            .motion(SANDBAG_STAY)
            .cloned()
            .with_context(|| format!("找不到试炼场沙袋动画 {SANDBAG_STAY}"))?;
        let idle_motion = scripts
            .motion(PLAYER_IDLE)
            .cloned()
            .with_context(|| format!("找不到角色待机动作 {PLAYER_IDLE}"))?;
        let idle_clock = FrameClock::new(&idle_motion, &[]);
        let background =
            camera::Backdrop::new(&resources, &room).context("合成风拳流训练房背景")?;
        let room_npc_count = room.animations.len();
        let motions: Vec<String> = scripts.motions.keys().cloned().collect();
        let mut selected_motion =
            std::env::var("DNF_LAB_MOTION").unwrap_or_else(|_| DEFAULT_BROWSER_MOTION.to_string());
        if scripts.motion(&selected_motion).is_none() {
            selected_motion = motions[0].clone();
        }
        let mut frame_index = std::env::var("DNF_LAB_FRAME")
            .ok()
            .and_then(|value| value.parse::<u32>().ok())
            .unwrap_or(DEFAULT_BROWSER_FRAME);
        let frame_count = scripts
            .motion(&selected_motion)
            .map(|motion| motion.frames.len())
            .unwrap_or(0);
        if frame_count > 0 {
            frame_index = frame_index.min(frame_count as u32 - 1);
        }

        let view_mode = if std::env::var("DNF_LAB_VIEW").is_ok_and(|value| value == "browser") {
            ViewMode::Browser
        } else if std::env::var("DNF_LAB_VIEW").is_ok_and(|v| v == "classic")
            || (std::env::var_os("DNF_LAB_SKILL").is_none()
                && std::env::var_os("DNF_LAB_TRIAL_MS").is_some())
        {
            ViewMode::Trial
        } else {
            ViewMode::Practice
        };

        let target_x = std::env::var("DNF_LAB_TARGET_X")
            .ok()
            .and_then(|value| value.parse::<f32>().ok())
            .filter(|value| value.is_finite() && *value > 0.0)
            .unwrap_or(100.0);
        let variant = std::env::var("DNF_LAB_VARIANT")
            .ok()
            .and_then(|value| value.parse::<u8>().ok())
            .filter(|value| *value <= 2)
            .unwrap_or(0);
        let initial_hp = std::env::var("DNF_LAB_HP")
            .ok()
            .and_then(|value| value.parse::<f32>().ok())
            .filter(|value| value.is_finite())
            .unwrap_or(10_000.0)
            .clamp(0.0, 10_000.0);
        let still = std::env::var("DNF_LAB_STILL")
            .ok()
            .is_some_and(|value| value != "0");
        let catalog = six_profession_catalog();
        let exe = std::env::current_exe()?;
        let layout_path = exe.with_file_name("DNFSkillRust.skills.json");
        let (shortcuts, layout_path, layout_warning) =
            match shortcuts::Shortcuts::load(&layout_path) {
                Ok(saved) => (saved, Some(layout_path), None),
                Err(e) => (
                    shortcuts::Shortcuts::default(),
                    None,
                    Some(format!("配栏读取失败，保留原文件，本次修改不保存  {e}")),
                ),
            };
        let primary = shortcuts.bar(shortcuts.last).primary().unwrap_or_else(|| {
            shortcuts::Binding::default_for(catalog.find(BLOOD_SWORD_KEY).unwrap())
        });
        let requested = std::env::var("DNF_LAB_SKILL")
            .ok()
            .and_then(|s| s.parse().ok())
            .and_then(|k| catalog.find(k))
            .filter(|s| s.job != 10);
        let selected = requested.unwrap_or_else(|| primary.skill());
        let catalog_variant = std::env::var("DNF_LAB_VARIANT")
            .ok()
            .and_then(|s| s.parse::<u32>().ok())
            .filter(|&v| (v as usize) < selected.controls().tags.len())
            .unwrap_or_else(|| {
                if requested.is_some() {
                    selected.controls().selected
                } else {
                    primary.variant
                }
            });
        let selected = shortcuts::Binding {
            key: selected.key(),
            variant: catalog_variant,
        };
        let browse_only = !selected.playable();
        let initial = if browse_only { primary } else { selected };
        let mut show_catalog =
            browse_only || std::env::var("DNF_LAB_CATALOG").is_ok_and(|value| value == "1");
        let load_game =
            |key, variant| practice::Practice::load_with_library(key, variant, resources.clone());
        let mut practice = match load_game(initial.key, initial.variant) {
            Ok(game) => game,
            // A saved selection may belong to an earlier version.
            // Keep its book open and its layout intact. Explicit runs must
            // report errors instead of recording the wrong profession.
            Err(_) if requested.is_none() && !initial.skill().is_legacy() => {
                show_catalog = true;
                load_game(BLOOD_SWORD_KEY, 0)?
            }
            Err(e) => return Err(e),
        };
        let key_path = exe.with_file_name("DNFSkillRust.keys.json");
        match keybind::Keymap::load(&key_path) {
            Ok(keys) => practice.keys = keys,
            Err(_) => practice.notify("键位读取失败，已使用默认键位。按 F2 重新设置"),
        }
        let mut trial = BloodSwordTrial::from_scripts_with_variant_hp(
            &scripts, target_x, 1, variant, initial_hp,
        )
        .context("创建 0:103 试招时间线")?;
        trial.set_still(still);
        if let Ok(raw) = std::env::var("DNF_LAB_TRIAL_MS")
            && let Ok(ms) = raw.parse::<f64>()
        {
            trial.run_until(ms_to_ticks(ms));
        }
        let sound_cursor = trial.events().len();
        let screenshot_path = std::env::var_os("DNF_LAB_SCREENSHOT").map(PathBuf::from);
        let audio = if headless
            || screenshot_path.is_some()
            || std::env::var_os("DNF_LAB_NO_AUDIO").is_some()
        {
            None
        } else {
            match AudioEngine::open_default() {
                Ok(engine) => Some(engine),
                Err(error) => {
                    eprintln!("audio output disabled: {error}");
                    None
                }
            }
        };

        let room_npcs =
            scene::dojo::Decorations::load(&room, &scripts, &practice.session.media().scripts)?;
        let mut app = Self {
            practice,
            trial_camera: camera::Interactive::default(),
            icons: hud::Icons::default(),
            shortcuts,
            key_path,
            key_editor: None,
            layout_path,
            layout_warning,
            book: menu::Book::new(selected),
            resources,
            edit_packs: false,
            scripts,
            character,
            room,
            target,
            idle_motion,
            idle_clock,
            room_npcs,
            room_started: Instant::now(),
            room_time_offset_ms: std::env::var("DNF_LAB_ROOM_MS")
                .ok()
                .and_then(|value| value.parse::<f64>().ok())
                .unwrap_or(0.0),
            freeze_room_clock: std::env::var_os("DNF_LAB_FREEZE_ROOM").is_some(),
            npc_frames: vec![u32::MAX; room_npc_count],
            target_frame: u32::MAX,
            motions,
            view_mode,
            selected_motion,
            frame_index,
            playing: false,
            last_advance: Instant::now(),
            trial,
            target_x,
            variant,
            initial_hp,
            still,
            audio,
            sound_cursor,
            trial_playing: false,
            trial_last_wall: Instant::now(),
            trial_accumulator: Duration::ZERO,
            preview: Arc::new(RgbaCanvas::new(canvas[0], canvas[1], BACKGROUND)),
            gpu_enabled,
            gpu_scene: None,
            preview_generation: 1,
            error: None,
            background,
            scene_cache: Default::default(),
            show_debug: std::env::var("DNF_LAB_DEBUG").is_ok_and(|value| value == "1"),
            show_catalog,
            screenshot_path,
            screenshot_requested: false,
            scene_warning: None,
        };
        if view_mode == ViewMode::Trial && std::env::var_os("DNF_LAB_AUTOPLAY").is_some() {
            app.trial_playing = true;
            app.trial_last_wall = Instant::now();
        }
        if !headless {
            if view_mode == ViewMode::Practice
                && app.screenshot_path.is_none()
                && std::env::var_os("DNF_LAB_NO_PREWARM").is_none()
            {
                app.practice.enable_prewarm(app.audio.is_some());
            }
            app.prewarm_trial_caches();
            app.refresh_preview();
        }
        Ok(app)
    }

    fn current_frame_count(&self) -> usize {
        self.scripts
            .motion(&self.selected_motion)
            .map(|m| m.frames.len())
            .unwrap_or(0)
    }

    fn current_frame_ms(&self) -> Option<f32> {
        self.scripts
            .motion(&self.selected_motion)
            .and_then(|m| m.frames.iter().find(|f| f.index == self.frame_index))
            .map(|f| f.duration_ms)
    }

    fn set_preview(&mut self, result: std::result::Result<RgbaCanvas, String>) {
        match result {
            Ok(canvas) => {
                self.gpu_scene = None;
                self.preview = Arc::new(canvas);
                self.preview_generation = self.preview_generation.wrapping_add(1).max(1);
                self.error = None;
            }
            Err(error) => self.error = Some(error),
        }
    }

    fn refresh_preview(&mut self) {
        if self.view_mode == ViewMode::Practice {
            self.refresh_session();
        } else if self.view_mode == ViewMode::Trial {
            self.refresh_trial_preview();
        } else {
            self.refresh_browser_preview();
        }
    }

    fn room_time_ms(&self) -> f64 {
        if self.freeze_room_clock {
            self.room_time_offset_ms
        } else {
            self.room_time_offset_ms + self.room_started.elapsed().as_secs_f64() * 1000.0
        }
    }

    fn push_room_npcs<'a>(
        &self,
        npcs: &'a [RoomNpc],
        sprites: &mut Vec<SceneSprite<'a>>,
        now_ms: f64,
    ) {
        for npc in npcs {
            sprites.push(SceneSprite {
                transform: None,
                motion: &npc.motion,
                frame_index: room_npc_frame(npc, now_ms),
                anchor: npc.anchor,
                facing: 1,
                avatar: None,
                scale: self.room.view_scale,
            });
        }
    }

    fn tick_room(&mut self, ctx: &egui::Context) {
        let now_ms = self.room_time_ms();
        let frames: Vec<u32> = self
            .room_npcs
            .default
            .iter()
            .map(|npc| room_npc_frame(npc, now_ms))
            .collect();
        let target_frame = self.target_idle_frame(now_ms);
        if frames != self.npc_frames || target_frame != self.target_frame {
            self.npc_frames = frames;
            self.target_frame = target_frame;
            self.refresh_preview();
        }
        ctx.request_repaint_after(Duration::from_millis(25));
    }

    fn target_idle_frame(&self, now_ms: f64) -> u32 {
        ((now_ms / SANDBAG_IDLE_FRAME_MS).floor() as usize % self.target.frames.len()) as u32
    }

    fn idle_view(&self, now_ms: f64) -> Option<(String, u32)> {
        let duration_ms = ticks_to_ms(self.idle_clock.duration());
        if duration_ms <= 0.0 {
            return None;
        }
        let local = ms_to_ticks(now_ms.rem_euclid(duration_ms));
        self.idle_clock
            .frame_at(local)
            .map(|frame| (self.idle_motion.id.clone(), frame as u32))
    }

    fn refresh_browser_preview(&mut self) {
        let started = Instant::now();
        let Some(motion) = self.scripts.motion(&self.selected_motion).cloned() else {
            self.error = Some(format!("找不到动作脚本：{}", self.selected_motion));
            return;
        };
        let mut canvas = self.background.frame(camera::Pan::default());
        let mut sprites = Vec::new();
        self.push_room_npcs(&self.room_npcs.default, &mut sprites, self.room_time_ms());
        sprites.push(SceneSprite {
            transform: None,
            motion: &motion,
            frame_index: self.frame_index,
            anchor: entity_anchor(&self.room, ACTOR_WORLD[0], ACTOR_WORLD[1], 0.0),
            facing: 1,
            avatar: Some(&self.character),
            scale: self.room.view_scale,
        });
        let result = draw_sprites(&mut canvas, &self.resources, &sprites)
            .map(|()| canvas)
            .map_err(|error| error.to_string());
        self.set_preview(result);
        if std::env::var_os("DNF_LAB_TRACE").is_some() {
            eprintln!(
                "browser preview {:.1} ms",
                started.elapsed().as_secs_f64() * 1000.0
            );
        }
    }

    fn refresh_trial_preview(&mut self) {
        let started = Instant::now();
        let now_ms = self.room_time_ms();
        let actor = self
            .trial
            .actor_view()
            .map(|view| (view.motion_id.to_string(), view.frame_index as u32))
            .or_else(|| self.idle_view(now_ms));
        let object = self
            .trial
            .object_view()
            .map(|view| (view.motion_id.to_string(), view.frame_index as u32));
        let actor_motion = actor
            .as_ref()
            .and_then(|(id, _)| self.scripts.motion(id))
            .cloned();
        let object_motion = object
            .as_ref()
            .and_then(|(id, _)| self.scripts.motion(id))
            .cloned();
        let actor_layers: Vec<(String, u32)> = self
            .trial
            .actor_layer_views()
            .into_iter()
            .map(|view| (view.motion_id.to_string(), view.frame_index as u32))
            .collect();
        let actor_layer_motions: Vec<Option<MotionScript>> = actor_layers
            .iter()
            .map(|(id, _)| self.scripts.motion(id).cloned())
            .collect();
        let object_layers: Vec<(i32, String, u32)> = self
            .trial
            .object_layer_views()
            .into_iter()
            .map(|(layer_id, view)| {
                (
                    layer_id,
                    view.motion_id.to_string(),
                    view.frame_index as u32,
                )
            })
            .collect();
        let object_layer_motions: Vec<Option<MotionScript>> = object_layers
            .iter()
            .map(|(_, id, _)| self.scripts.motion(id).cloned())
            .collect();
        let dust = self
            .trial
            .dust_view()
            .map(|view| (view.motion_id.to_string(), view.frame_index as u32));
        let sword_fx = self
            .trial
            .sword_fx_view()
            .map(|view| (view.motion_id.to_string(), view.frame_index as u32));
        let dust_motion = dust
            .as_ref()
            .and_then(|(id, _)| self.scripts.motion(id))
            .cloned();
        let sword_fx_motion = sword_fx
            .as_ref()
            .and_then(|(id, _)| self.scripts.motion(id))
            .cloned();
        let mut sprites = Vec::new();
        self.push_room_npcs(&self.room_npcs.default, &mut sprites, now_ms);
        if let (Some(motion), Some((_, frame_index))) = (&dust_motion, &dust) {
            sprites.push(SceneSprite {
                transform: None,
                motion,
                frame_index: *frame_index,
                anchor: entity_anchor(&self.room, ACTOR_WORLD[0], ACTOR_WORLD[1] + 1.0, 0.0),
                facing: 1,
                avatar: None,
                scale: self.room.view_scale,
            });
        }
        if let (Some(motion), Some((_, frame_index))) = (&sword_fx_motion, &sword_fx) {
            sprites.push(SceneSprite {
                transform: None,
                motion,
                frame_index: *frame_index,
                anchor: entity_anchor(
                    &self.room,
                    ACTOR_WORLD[0] + self.trial.contact_actor_x().unwrap_or(0.0),
                    ACTOR_WORLD[1] + 1.0,
                    0.0,
                ),
                facing: 1,
                avatar: None,
                scale: self.room.view_scale,
            });
        }
        let target_frame = self.target_idle_frame(now_ms) as usize;
        sprites.push(SceneSprite {
            transform: None,
            motion: &self.target,
            frame_index: target_frame as u32,
            anchor: entity_anchor(
                &self.room,
                ACTOR_WORLD[0] + self.trial.target_x(),
                ACTOR_WORLD[1],
                0.0,
            ),
            facing: 1,
            avatar: None,
            scale: self.room.view_scale,
        });
        if let (Some(motion), Some((_, frame_index))) = (&actor_motion, &actor) {
            sprites.push(SceneSprite {
                transform: None,
                motion,
                frame_index: *frame_index,
                anchor: entity_anchor(
                    &self.room,
                    ACTOR_WORLD[0] + self.trial.actor_x(),
                    ACTOR_WORLD[1],
                    0.0,
                ),
                facing: 1,
                avatar: Some(&self.character),
                scale: self.room.view_scale,
            });
        }
        for (motion, layer) in actor_layer_motions.iter().zip(&actor_layers) {
            let (Some(motion), (_, frame_index)) = (motion, layer) else {
                continue;
            };
            sprites.push(SceneSprite {
                transform: None,
                motion,
                frame_index: *frame_index,
                anchor: entity_anchor(
                    &self.room,
                    ACTOR_WORLD[0] + self.trial.actor_x(),
                    ACTOR_WORLD[1],
                    0.0,
                ),
                facing: 1,
                avatar: None,
                scale: self.room.view_scale,
            });
        }
        // All 20066 layers share the contact position and local scale, even
        // when the actor has glided past the original contact point.
        let object_sprite = |motion, frame_index| {
            SceneSprite {
                transform: None,
                motion,
                frame_index,
                anchor: entity_anchor(
                    &self.room,
                    ACTOR_WORLD[0] + self.trial.object_origin_x().unwrap_or(OBJECT_FORWARD),
                    ACTOR_WORLD[1] + 1.0,
                    OBJECT_HEIGHT,
                ),
                facing: 1,
                avatar: None,
                scale: self.room.view_scale,
            }
            .with_object_scale(self.trial.object_scale())
        };
        for (motion, (layer_id, _, frame_index)) in object_layer_motions.iter().zip(&object_layers)
        {
            let Some(motion) = motion else {
                continue;
            };
            if *layer_id >= 0 {
                continue;
            }
            sprites.push(object_sprite(motion, *frame_index));
        }
        if let (Some(motion), Some((_, frame_index))) = (&object_motion, &object) {
            sprites.push(object_sprite(motion, *frame_index));
        }
        for (motion, (layer_id, _, frame_index)) in object_layer_motions.iter().zip(&object_layers)
        {
            let Some(motion) = motion else {
                continue;
            };
            if *layer_id < 0 {
                continue;
            }
            sprites.push(object_sprite(motion, *frame_index));
        }
        let mut canvas = self.background.frame(camera::Pan::default());
        let sprite_count = sprites.len();
        let draw = draw_sprites(&mut canvas, &self.resources, &sprites);
        if draw.is_ok() {
            let now = self.trial.now();
            if let Some(hit) = self.trial.events().iter().rev().find(|event| {
                event.tick <= now && matches!(event.kind, dnf_sim::SimEventKind::Hit { .. })
            }) {
                let age_ms = ticks_to_ms(dnf_core::Tick(now.0.saturating_sub(hit.tick.0)));
                if age_ms < 190.0 {
                    let center = entity_anchor(
                        &self.room,
                        ACTOR_WORLD[0] + self.trial.target_x() + 16.5,
                        ACTOR_WORLD[1],
                        76.5,
                    );
                    let scale = canvas.width as f32 / 1152.0;
                    dnf_render::draw_hit_burst(&mut canvas, center, age_ms as f32, scale);
                }
            }
        }
        let result = draw.map(|()| canvas).map_err(|error| error.to_string());
        self.set_preview(result);
        if std::env::var_os("DNF_LAB_TRACE").is_some() {
            eprintln!(
                "trial preview {:.1} ms t={:.1} sprites={}",
                started.elapsed().as_secs_f64() * 1000.0,
                self.trial.elapsed_ms(),
                sprite_count
            );
        }
    }

    fn reset_trial(&mut self) {
        match BloodSwordTrial::from_scripts_with_variant_hp(
            &self.scripts,
            self.target_x,
            1,
            self.variant,
            self.initial_hp,
        ) {
            Ok(mut trial) => {
                trial.set_still(self.still);
                self.trial = trial;
                self.sound_cursor = 0;
                self.trial_accumulator = Duration::ZERO;
                self.trial_playing = false;
                self.trial_last_wall = Instant::now();
                if self.view_mode == ViewMode::Trial {
                    self.refresh_trial_preview();
                }
            }
            Err(error) => self.error = Some(error.to_string()),
        }
    }

    fn reset_trial_to_ms(&mut self, ms: f64) {
        match BloodSwordTrial::from_scripts_with_variant_hp(
            &self.scripts,
            self.target_x,
            1,
            self.variant,
            self.initial_hp,
        ) {
            Ok(mut trial) => {
                trial.set_still(self.still);
                trial.run_until(dnf_core::Tick((ms * TICKS_PER_MS as f64).round() as u64));
                self.trial = trial;
                self.sound_cursor = self.trial.events().len();
                self.trial_accumulator = Duration::ZERO;
                self.trial_playing = false;
                self.trial_last_wall = Instant::now();
                if self.view_mode == ViewMode::Trial {
                    self.refresh_trial_preview();
                }
            }
            Err(error) => self.error = Some(error.to_string()),
        }
    }

    fn step_frame(&mut self, delta: i32) {
        let count = self.current_frame_count();
        if count == 0 {
            return;
        }
        let next = (self.frame_index as i32 + delta).clamp(0, count as i32 - 1);
        if next as u32 != self.frame_index {
            self.frame_index = next as u32;
            self.refresh_browser_preview();
        }
    }

    fn tick_browser(&mut self, ctx: &egui::Context) {
        if self.view_mode != ViewMode::Browser || !self.playing {
            return;
        }
        let count = self.current_frame_count();
        if count == 0 {
            return;
        }
        let interval = self
            .current_frame_ms()
            .map(|ms| Duration::from_secs_f32((ms / 1000.0).max(0.01)))
            .unwrap_or(Duration::from_millis(80));
        if self.last_advance.elapsed() >= interval {
            self.frame_index = ((self.frame_index as usize + 1) % count) as u32;
            self.last_advance = Instant::now();
            self.refresh_browser_preview();
        }
        ctx.request_repaint_after(Duration::from_millis(8));
    }

    /// Fill the global decoded/premultiplied/bounds caches before the window
    /// starts accepting input, so the first heavy explosion ticks do not miss
    /// the 16.7 ms budget on a cold layer image.
    fn prewarm_trial_caches(&mut self) {
        if self.view_mode != ViewMode::Trial
            || std::env::var_os("DNF_LAB_SCREENSHOT").is_some()
            || std::env::var_os("DNF_LAB_NO_PREWARM").is_some()
        {
            return;
        }
        let warm_started = Instant::now();
        let mut warm_previews = 0usize;
        let Ok(placeholder) =
            BloodSwordTrial::from_scripts_with_variant_hp(&self.scripts, 100.0, 1, 0, 10_000.0)
        else {
            return;
        };
        let saved = std::mem::replace(&mut self.trial, placeholder);
        for variant in [0u8, 2] {
            let Ok(warm) = BloodSwordTrial::from_scripts_with_variant_hp(
                &self.scripts,
                100.0,
                1,
                variant,
                10_000.0,
            ) else {
                continue;
            };
            self.trial = warm;
            while !self.trial.is_ended() && self.trial.elapsed_ms() < 1600.0 {
                self.trial.advance();
                self.refresh_trial_preview();
                warm_previews += 1;
            }
        }
        self.trial = saved;
        self.refresh_trial_preview();
        if std::env::var_os("DNF_LAB_TRACE").is_some() {
            eprintln!(
                "prewarm complete in {:.1} ms ({} previews)",
                warm_started.elapsed().as_secs_f64() * 1000.0,
                warm_previews
            );
        }
    }

    fn tick_trial(&mut self, ctx: &egui::Context) {
        if self.view_mode != ViewMode::Trial || !self.trial_playing {
            return;
        }
        if self.trial.is_ended() {
            self.trial_playing = false;
            return;
        }
        let now = Instant::now();
        let elapsed = now.duration_since(self.trial_last_wall);
        self.trial_last_wall = now;
        self.trial_accumulator += elapsed.min(Duration::from_millis(250));
        let before = self.trial_visual_signature();
        let mut advanced = false;
        while self.trial_accumulator >= TRIAL_STEP && !self.trial.is_ended() {
            self.trial_accumulator -= TRIAL_STEP;
            if !self.trial.advance() {
                break;
            }
            advanced = true;
        }
        self.play_pending_sounds();
        if advanced && self.trial_visual_signature() != before {
            self.refresh_trial_preview();
        }
        if self.trial.is_ended() {
            self.trial_playing = false;
        } else {
            ctx.request_repaint_after(Duration::from_millis(8));
        }
    }

    fn play_pending_sounds(&mut self) {
        let end = self.trial.events().len();
        if self.sound_cursor >= end {
            return;
        }
        let keys: Vec<String> = self.trial.events()[self.sound_cursor..end]
            .iter()
            .filter_map(|event| match &event.kind {
                dnf_sim::SimEventKind::Sound { key, .. } => Some(key.clone()),
                _ => None,
            })
            .collect();
        self.sound_cursor = end;
        let Some(audio) = &self.audio else {
            return;
        };
        for key in keys {
            let Some(file) = dnf_audio::file_for_cue(&key) else {
                continue;
            };
            let Some((bytes, _path)) = self.resources.find_audio(file) else {
                eprintln!("sound {key}: missing sound-pack entry {file}");
                continue;
            };
            if std::env::var_os("DNF_LAB_TRACE").is_some() {
                eprintln!("sound cue {key} -> {file} ({} bytes)", bytes.len());
            }
            if let Err(error) = audio.play_ogg(bytes.to_vec()) {
                eprintln!("sound {key}: {error}");
            }
        }
    }

    fn trial_visual_signature(&self) -> String {
        use std::fmt::Write as _;
        let mut signature = String::new();
        if let Some(view) = self.trial.actor_view() {
            let _ = write!(signature, "a{}:{};", view.motion_id, view.frame_index);
        }
        if let Some(view) = self.trial.object_view() {
            let _ = write!(signature, "o{}:{};", view.motion_id, view.frame_index);
        }
        for view in self.trial.actor_layer_views() {
            let _ = write!(signature, "l{}:{};", view.motion_id, view.frame_index);
        }
        for (layer_id, view) in self.trial.object_layer_views() {
            let _ = write!(
                signature,
                "g{}:{}:{};",
                layer_id, view.motion_id, view.frame_index
            );
        }
        if let Some(view) = self.trial.dust_view() {
            let _ = write!(signature, "d{}:{};", view.motion_id, view.frame_index);
        }
        if let Some(view) = self.trial.sword_fx_view() {
            let _ = write!(signature, "f{}:{};", view.motion_id, view.frame_index);
        }
        let now = self.trial.now();
        if let Some(hit) = self.trial.events().iter().rev().find(|event| {
            event.tick <= now && matches!(event.kind, dnf_sim::SimEventKind::Hit { .. })
        }) {
            let age_ticks = now.0.saturating_sub(hit.tick.0);
            if ticks_to_ms(dnf_core::Tick(age_ticks)) < 190.0 {
                let _ = write!(signature, "h{age_ticks};");
            }
        }
        signature
    }

    fn left_panel(&mut self, ui: &mut egui::Ui) {
        egui::Panel::left("control-panel")
            .resizable(true)
            .default_size(360.0)
            .size_range(310.0..=500.0)
            .show(ui, |ui| {
                ui.add_space(8.0);
                ui.heading("DNFSkillRust");
                ui.label("职业技能试验场");
                ui.horizontal(|ui| {
                    if ui.button("技能页  K").clicked() {
                        self.open_book();
                    }
                    if self.view_mode == ViewMode::Practice && ui.button("键位  F2").clicked() {
                        self.open_keys(ui.ctx());
                    }
                    if ui.button("资源目录…").clicked() {
                        self.edit_packs = true;
                    }
                });
                ui.add_space(4.0);
                let before = self.view_mode;
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut self.view_mode, ViewMode::Practice, "职业试炼");
                    ui.selectable_value(&mut self.view_mode, ViewMode::Trial, "血气之刃兼容");
                    ui.selectable_value(&mut self.view_mode, ViewMode::Browser, "动作浏览");
                });
                if self.view_mode != before {
                    self.playing = false;
                    self.trial_playing = false;
                    self.refresh_preview();
                }
                ui.separator();
                match self.view_mode {
                    ViewMode::Practice => {
                        let job = self.practice.selected().key().profession();
                        egui::ScrollArea::vertical()
                            .id_salt("room-settings")
                            .show(ui, |ui| {
                                self.practice.controls(ui, self.shortcuts.bar(job));
                            });
                    }
                    ViewMode::Trial => self.trial_controls(ui),
                    ViewMode::Browser => self.browser_controls(ui),
                }
            });
    }

    fn trial_controls(&mut self, ui: &mut egui::Ui) {
        let mut variant = self.variant;
        egui::ComboBox::from_label("强化")
            .selected_text(match variant {
                1 => "VP1 · 强化 I",
                2 => "VP2 · 强化 II",
                _ => "普通",
            })
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut variant, 0, "普通");
                ui.selectable_value(&mut variant, 1, "VP1 · 强化 I");
                ui.selectable_value(&mut variant, 2, "VP2 · 强化 II");
            });
        if variant != self.variant {
            self.variant = variant;
            self.reset_trial();
        }
        let mut initial_hp = self.initial_hp;
        if ui
            .add(
                egui::Slider::new(&mut initial_hp, 0.0..=10_000.0)
                    .integer()
                    .show_value(false)
                    .text(format!("初始 HP  {:.0}", self.initial_hp)),
            )
            .changed()
        {
            self.initial_hp = initial_hp;
            self.reset_trial();
        }
        let mut still = self.still;
        if ui
            .checkbox(&mut still, "原地刺击（按住后方向键）")
            .changed()
        {
            self.still = still;
            self.reset_trial();
        }
        ui.label(egui::RichText::new("狂战士 · 血气之刃").strong());
        ui.label(
            egui::RichText::new("普通形态 · 巨剑 · 等级 38 · 攻速 169.5%")
                .small()
                .weak(),
        );
        ui.label("目标位于前方 100 px；箭头与对象命中为当前已核对的普通命中路径。");
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            if ui
                .button(if self.trial_playing {
                    "暂停  F4"
                } else {
                    "播放  F4"
                })
                .clicked()
            {
                self.trial_playing = !self.trial_playing;
                self.trial_last_wall = Instant::now();
                self.trial_accumulator = Duration::ZERO;
            }
            if ui.button("重置").clicked() {
                self.reset_trial();
            }
            if ui
                .add_enabled(!self.trial.is_ended(), egui::Button::new("推进 19.5 ms"))
                .clicked()
            {
                self.trial_playing = false;
                self.trial.advance();
                self.refresh_trial_preview();
            }
        });
        let mut ms = self.trial.elapsed_ms() as f32;
        if ui
            .add(
                egui::Slider::new(&mut ms, 0.0..=TRIAL_END_MS)
                    .step_by(0.5)
                    .show_value(false)
                    .text("模拟时间 ms"),
            )
            .changed()
        {
            self.reset_trial_to_ms(f64::from(ms));
        }
        ui.add_space(4.0);
        ui.label(format!("t = {:.1} ms", self.trial.elapsed_ms()));
        ui.label(format!(
            "技能冷却可再施放：{:.1} ms（剩余 {:.1} ms）",
            dnf_sim::ticks_to_ms(self.trial.cooldown_ready_at()),
            self.trial.cooldown_remaining_ms()
        ));
        ui.label(format!("HP：{:.0} / 10000", self.trial.actor_hp()));
        if let Some(view) = self.trial.actor_view() {
            let actor = view.motion_id.rsplit('/').next().unwrap_or(view.motion_id);
            ui.label(format!("角色动作：{actor} · 帧 {}", view.frame_index));
        } else {
            ui.label("角色动作：结束");
        }
        if let Some(view) = self.trial.object_view() {
            let object = view.motion_id.rsplit('/').next().unwrap_or(view.motion_id);
            ui.label(format!("对象 20066：{object} · 帧 {}", view.frame_index));
        } else if self.trial.object_spawned() {
            ui.label("对象 20066：已构造，等待首次更新");
        } else {
            ui.label("对象 20066：尚未生成");
        }
        ui.label(format!("已发生命中记录：{} 条", self.trial.hit_count()));
        ui.label(format!(
            "写入账本：{} 次（attack 1 / bleed {}；每次归一化记 1，不是真实伤害值）",
            self.trial.write_count(),
            self.trial.bleed_write_count()
        ));
        ui.separator();
        ui.label(
            egui::RichText::new(
                "时钟：世界更新 19.5 ms / 1 次，tick 0.5 ms\n\
                 已对齐：195 / 390 / 429 / 448.5 / 468 / 858 ms；写入 468 / 507…6513 ms\n\
                 已实现：普通/VP1/VP2命中与空挥；尚未实现：真实数值伤害、被动、其他分支\n\
                 预览：CPU 合成 → wgpu 纹理回调；非实机画面",
            )
            .small()
            .weak(),
        );
    }

    fn browser_controls(&mut self, ui: &mut egui::Ui) {
        let all_motions = self.motions.clone();
        ui.label(format!(
            "动作 {} · 帧 {} · 攻击 {} · 角色 {}",
            self.scripts.motions.len(),
            self.scripts
                .motions
                .values()
                .map(|m| m.frames.len())
                .sum::<usize>(),
            self.scripts.attacks.len(),
            self.character.layers.len()
        ));
        ui.label("动作脚本");
        ui.add_space(4.0);
        egui::ScrollArea::vertical()
            .id_salt("motion-list")
            .max_height(310.0)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for id in &all_motions {
                    let selected = *id == self.selected_motion;
                    if ui.selectable_label(selected, id).clicked() {
                        self.selected_motion = id.clone();
                        self.frame_index = 0;
                        self.playing = false;
                        self.refresh_browser_preview();
                    }
                }
            });
        ui.separator();
        ui.label(format!("当前动作：{}", self.selected_motion));
        let frame_count = self.current_frame_count();
        ui.horizontal(|ui| {
            if ui
                .add_enabled(self.frame_index > 0, egui::Button::new("上一帧"))
                .clicked()
            {
                self.playing = false;
                self.step_frame(-1);
            }
            if ui
                .add_enabled(
                    (self.frame_index as usize + 1) < frame_count,
                    egui::Button::new("下一帧"),
                )
                .clicked()
            {
                self.playing = false;
                self.step_frame(1);
            }
            if ui
                .button(if self.playing {
                    "暂停  F4"
                } else {
                    "播放  F4"
                })
                .clicked()
            {
                self.playing = !self.playing;
                self.last_advance = Instant::now();
            }
        });
        if frame_count > 0 {
            let max = (frame_count - 1) as u32;
            if ui
                .add(
                    egui::Slider::new(&mut self.frame_index, 0..=max)
                        .show_value(false)
                        .text("帧号")
                        .integer(),
                )
                .changed()
            {
                self.playing = false;
                self.refresh_browser_preview();
            }
        }
        ui.label(
            egui::RichText::new(format!(
                "帧 {} / {} · 延时 {:.0} ms",
                self.frame_index,
                frame_count.saturating_sub(1),
                self.current_frame_ms().unwrap_or(0.0)
            ))
            .small()
            .weak(),
        );
        ui.add_space(8.0);
        ui.label(
            egui::RichText::new(
                "← / → 逐帧\n角色外观由 .character.dnfscript 展开\n使用所选 NPK 和程序内嵌的动作脚本",
            )
            .small()
            .weak(),
        );
    }
}

fn catalog_details(ui: &mut egui::Ui, skill: &SkillRecord) {
    let catalog = six_profession_catalog();
    let profession = catalog
        .profession(skill.job, skill.branch)
        .expect("catalog skill has its profession");

    ui.heading(format!("{}  {}", skill.key(), skill.name));
    ui.label(egui::RichText::new(format!("{}  ·  {}", skill.original, profession.name)).weak());
    ui.label(format!(
        "类型：{}（{}） · 等级 {}/{} · 动作槽 {}",
        skill.kind.label_zh(),
        skill.kind_source.label_zh(),
        skill
            .learned_level()
            .map_or_else(|| "未知".into(), |level| level.to_string()),
        skill.maximum,
        skill
            .action
            .map(|value| value.to_string())
            .unwrap_or_else(|| "无".to_owned())
    ));
    let range = |values: &[u32], unit: &str| {
        if values.is_empty() {
            return "未记录".to_owned();
        }
        values
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join(" → ")
            + unit
    };
    ui.label(format!(
        "冷却 {} · 消耗 {} · 窗口 {}",
        range(&skill.cooldown, " ms"),
        range(&skill.cost, ""),
        skill
            .window_ms
            .map(|value| format!("{value} ms"))
            .unwrap_or_else(|| "未记录".to_owned())
    ));
    let Some(hashes) = &skill.hashes else {
        ui.label(format!("技能文件  {}", skill.path));
        ui.label(format!("资料来源  {}", skill.source()));
        ui.label(format!("演示场景  {} 条", skill.scenario_count()));
        return;
    };
    ui.label(format!(
        "来源：{} · 旧目录 {} · manifest 摘要 {}…",
        skill.path,
        skill.source_dir,
        hashes.manifest_sha256.chars().take(16).collect::<String>()
    ));
    ui.label(format!(
        "旧验收状态：{} · {} · 等级表 {} 行 · 静态参数 {} 个",
        skill.legacy_status,
        skill.cases_schema.label_zh(),
        skill
            .manifest
            .get("levelRows")
            .and_then(|value| value.as_array())
            .map_or(0, Vec::len),
        skill
            .manifest
            .get("static")
            .and_then(|value| value.as_array())
            .map_or(0, Vec::len)
    ));
    match skill.cases_schema {
        CaseSchema::Scenarios => {
            ui.label(format!(
                "旧 cases 场景 {} 条：{}",
                skill.scenario_count(),
                skill.scenario_names().join("、")
            ));
        }
        CaseSchema::Legacy => {
            let keys = skill
                .cases
                .as_object()
                .map(|object| object.keys().cloned().collect::<Vec<_>>().join(" / "))
                .unwrap_or_default();
            ui.label(format!("旧 cases 字段（原样保留）：{keys}"));
        }
        CaseSchema::Unrecorded => {
            ui.label("未记录演示场景");
        }
    }
    ui.separator();
}

fn install_cjk_font(ctx: &egui::Context) {
    let Some(bytes) = std::env::var_os("WINDIR")
        .map(PathBuf::from)
        .and_then(|root| std::fs::read(root.join("Fonts/simhei.ttf")).ok())
    else {
        return;
    };
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        "dnf-cjk".to_owned(),
        Arc::new(egui::FontData::from_owned(bytes)),
    );
    fonts
        .families
        .entry(egui::FontFamily::Proportional)
        .or_default()
        .insert(0, "dnf-cjk".to_owned());
    fonts
        .families
        .entry(egui::FontFamily::Monospace)
        .or_default()
        .push("dnf-cjk".to_owned());
    ctx.set_fonts(fonts);
}

fn trial_status(app: &LabApp) -> String {
    if app.view_mode == ViewMode::Practice {
        let w = app.practice.session.world();
        return format!(
            "{}   /   {:.1} ms    ·    场上对象 {}    ·    特效 {}",
            app.practice.selected().name,
            w.time(),
            w.objects().len(),
            w.effects().len()
        );
    }
    let actor = app
        .trial
        .actor_view()
        .map(|view| {
            format!(
                "{}#{}",
                view.motion_id.rsplit('/').next().unwrap_or(view.motion_id),
                view.frame_index
            )
        })
        .unwrap_or_else(|| "idle".into());
    format!(
        "0:103 · t={:.1} ms · actor={} · hits={} · writes={} (bleed {}) · 预览 {}×{} · 第 {} 代纹理 · 非实机画面",
        app.trial.elapsed_ms(),
        actor,
        app.trial.hit_count(),
        app.trial.write_count(),
        app.trial.bleed_write_count(),
        PREVIEW_WIDTH,
        PREVIEW_HEIGHT,
        app.preview_generation
    )
}

impl LabApp {
    fn update_controls(&mut self, ui: &mut egui::Ui) {
        let shortcut = |want| {
            ui.input(|i| {
                i.events.iter().any(|e| matches!(e,
                    egui::Event::Key { key, pressed: true, repeat: false, modifiers, .. }
                        if *key == want && !modifiers.command && !modifiers.alt && !modifiers.ctrl
                ))
            })
        };
        if (self.view_mode == ViewMode::Practice || self.show_catalog) && shortcut(egui::Key::F2) {
            self.open_keys(ui.ctx());
            return;
        }
        let was_open = self.show_catalog;
        let toggle = !ui.ctx().egui_wants_keyboard_input() && shortcut(egui::Key::K);
        if !was_open && shortcut(egui::Key::F1) {
            self.show_debug = !self.show_debug;
        }
        let close = was_open && shortcut(egui::Key::Escape) && !self.book.dismiss_picker();
        if was_open && (toggle || close) {
            self.close_book(ui.ctx());
        } else if toggle {
            self.open_book();
        }
        if self.view_mode == ViewMode::Practice {
            let bar = self
                .shortcuts
                .bar(self.practice.selected().key().profession());
            match self.practice.tick(
                ui,
                !self.show_catalog && !was_open,
                self.gpu_scene.is_some(),
                bar,
                &self.resources,
                self.audio.as_ref(),
            ) {
                Ok(true) => self.refresh_session(),
                Ok(false) => self.tick_room(ui.ctx()),
                Err(e) => self.error = Some(e.to_string()),
            }
        } else {
            self.tick_room(ui.ctx());
        }
        self.tick_browser(ui.ctx());
        self.tick_trial(ui.ctx());
        if !self.show_catalog
            && !was_open
            && self.view_mode != ViewMode::Practice
            && !ui.ctx().egui_wants_keyboard_input()
        {
            if self.view_mode == ViewMode::Trial {
                if ui.input(|i| i.key_pressed(egui::Key::A)) && !self.trial_playing {
                    self.reset_trial();
                    self.trial_playing = true;
                    self.trial_last_wall = Instant::now();
                    self.trial_accumulator = Duration::ZERO;
                }
                if ui.input(|i| i.key_pressed(egui::Key::R)) {
                    self.reset_trial();
                }
                if self.show_debug && shortcut(egui::Key::F4) {
                    self.trial_playing = !self.trial_playing;
                    self.trial_last_wall = Instant::now();
                    self.trial_accumulator = Duration::ZERO;
                }
                if self.show_debug
                    && ui.input(|i| i.key_pressed(egui::Key::ArrowRight))
                    && !self.trial.is_ended()
                {
                    self.trial_playing = false;
                    self.trial.advance();
                    self.refresh_trial_preview();
                }
            } else if self.show_debug {
                if ui.input(|i| i.key_pressed(egui::Key::ArrowRight)) {
                    self.playing = false;
                    self.step_frame(1);
                }
                if ui.input(|i| i.key_pressed(egui::Key::ArrowLeft)) {
                    self.playing = false;
                    self.step_frame(-1);
                }
                if shortcut(egui::Key::F4) {
                    self.playing = !self.playing;
                    self.last_advance = Instant::now();
                }
            }
        }

        if self.show_debug && !self.show_catalog {
            self.left_panel(ui);
            egui::Panel::bottom("status-bar").show(ui, |ui| match &self.error {
                Some(error) => {
                    ui.colored_label(egui::Color32::from_rgb(255, 120, 120), error);
                }
                None => {
                    ui.label(trial_status(self));
                }
            });
        }
    }

    fn show_canvas(&mut self, ui: &mut egui::Ui) {
        let central = if self.show_debug && !self.show_catalog && self.key_editor.is_none() {
            egui::Frame::default()
        } else {
            egui::Frame::NONE
        };
        egui::CentralPanel::default().frame(central).show(ui, |ui| {
            ui.style_mut().spacing.item_spacing = egui::vec2(0.0, 0.0);
            let available = ui.available_size();
            let scale = (available.x / PREVIEW_WIDTH as f32)
                .min(available.y / PREVIEW_HEIGHT as f32)
                .max(0.01);
            let size = egui::vec2(PREVIEW_WIDTH as f32 * scale, PREVIEW_HEIGHT as f32 * scale);
            ui.add_space(((available.y - size.y) * 0.5).max(0.0));
            ui.horizontal(|ui| {
                ui.add_space(((available.x - size.x) * 0.5).max(0.0));
                let (rect, _response) = ui.allocate_exact_size(size, egui::Sense::hover());
                ui.painter()
                    .add(eframe::egui_wgpu::Callback::new_paint_callback(
                        rect,
                        PreviewCallback {
                            image: self.preview.clone(),
                            scene: self.gpu_scene.clone(),
                            generation: self.preview_generation,
                        },
                    ));
                if self.key_editor.is_some() {
                    self.edit_keys(ui, rect);
                } else if self.show_catalog {
                    self.skill_page(ui, rect);
                } else if self.view_mode == ViewMode::Practice {
                    let bar = self
                        .shortcuts
                        .bar(self.practice.selected().key().profession());
                    let action = hud::Board::new(ui, rect, &self.resources, &mut self.icons).live(
                        &mut self.practice,
                        bar,
                        self.error.as_deref(),
                    );
                    if let Some(action) = action {
                        use hud::Action;
                        ui.ctx().request_repaint();
                        match action {
                            Action::Book => self.open_book(),
                            Action::Keys => self.open_keys(ui.ctx()),
                            Action::Settings => self.show_debug = !self.show_debug,
                            Action::Replay => {
                                let _ = self.practice.restart(true);
                            }
                            Action::Reset => {
                                let _ = self.practice.restart(false);
                            }
                            Action::Room => {
                                self.practice.target_type =
                                    if self.practice.session.world().targets().is_empty() {
                                        0
                                    } else {
                                        4
                                    };
                                let _ = self.practice.restart(false);
                            }
                            Action::Pause => {
                                self.practice.paused = !self.practice.paused;
                                self.practice.release();
                            }
                        }
                    }
                    // Hotbar clicks are processed after this frame's scene.
                    if self.practice.dirty
                        && ui.input(|i| i.pointer.any_click() || i.pointer.any_pressed())
                    {
                        ui.ctx().request_repaint();
                    }
                } else if self.view_mode == ViewMode::Trial {
                    draw_game_hud(ui, rect, scale, &self.trial, &self.error);
                }
            });
        });
    }
}

impl eframe::App for LabApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        // The editor owns the entire frame, including the event that closes it.
        if self.key_editor.is_none() {
            self.update_controls(ui);
        }
        self.show_canvas(ui);
        if let Some(path) = self.screenshot_path.clone()
            && ui.ctx().cumulative_frame_nr() >= 2
            && !self.screenshot_requested
        {
            self.screenshot_requested = true;
            let callback_ctx = ui.ctx().clone();
            ui.ctx().request_screenshot(move |image| {
                match save_screenshot(&path, &image) {
                    Ok(()) => eprintln!("screenshot saved: {}", path.display()),
                    Err(error) => eprintln!("screenshot failed: {error:#}"),
                }
                callback_ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            });
            ui.ctx().request_repaint();
        }
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.04, 0.04, 0.05, 1.0]
    }
}

fn draw_game_hud(
    ui: &egui::Ui,
    rect: egui::Rect,
    scale: f32,
    trial: &BloodSwordTrial,
    error: &Option<String>,
) {
    let painter = ui.painter();
    let at = |x: f32, y: f32| egui::pos2(rect.left() + x * scale, rect.top() + y * scale);
    let white = egui::Color32::from_rgb(235, 235, 235);
    let gold = egui::Color32::from_rgb(238, 202, 130);
    let muted = egui::Color32::from_rgb(175, 175, 185);
    painter.text(
        at(16.0, 92.0),
        egui::Align2::LEFT_TOP,
        "Lv120 Sandbag",
        egui::FontId::proportional(15.0 * scale),
        white,
    );
    let bar = egui::Rect::from_min_max(at(16.0, 118.0), at(525.0, 143.0));
    painter.rect_filled(
        bar,
        0.0,
        egui::Color32::from_rgba_unmultiplied(10, 10, 14, 205),
    );
    let fill = egui::Rect::from_min_max(at(20.0, 123.0), at(520.0, 138.0));
    painter.rect_filled(fill, 0.0, egui::Color32::from_rgb(158, 20, 24));
    let shine = egui::Rect::from_min_max(at(20.0, 123.0), at(520.0, 127.0));
    painter.rect_filled(
        shine,
        0.0,
        egui::Color32::from_rgba_unmultiplied(255, 96, 96, 130),
    );
    painter.text(
        at(536.0, 113.0),
        egui::Align2::LEFT_TOP,
        "∞",
        egui::FontId::proportional(22.0 * scale),
        white,
    );
    painter.text(
        at(454.0, 149.0),
        egui::Align2::LEFT_TOP,
        "×100%",
        egui::FontId::proportional(11.0 * scale),
        gold,
    );
    painter.text(
        at(1684.0, 12.0),
        egui::Align2::RIGHT_TOP,
        "× End Trial",
        egui::FontId::proportional(13.0 * scale),
        white,
    );
    painter.text(
        at(1684.0, 32.0),
        egui::Align2::RIGHT_TOP,
        "? Trial Mode Guide",
        egui::FontId::proportional(10.5 * scale),
        muted,
    );
    painter.text(
        at(850.0, 498.0),
        egui::Align2::CENTER_CENTER,
        "Challenger Neo: Berserker",
        egui::FontId::proportional(15.0 * scale),
        white,
    );
    painter.text(
        at(22.0, 925.0),
        egui::Align2::LEFT_BOTTOM,
        "A  血气之刃      R  重置      K  技能页",
        egui::FontId::proportional(12.0 * scale),
        egui::Color32::from_rgba_unmultiplied(235, 235, 235, 180),
    );
    let hp_fraction = (trial.actor_hp() / 10_000.0).clamp(0.0, 1.0);
    painter.text(
        at(1440.0, 886.0),
        egui::Align2::LEFT_TOP,
        format!("HP {:.0} / 10000", trial.actor_hp()),
        egui::FontId::proportional(12.0 * scale),
        white,
    );
    painter.rect_filled(
        egui::Rect::from_min_max(at(1440.0, 910.0), at(1672.0, 935.0)),
        0.0,
        egui::Color32::from_rgba_unmultiplied(10, 10, 14, 210),
    );
    painter.rect_filled(
        egui::Rect::from_min_max(at(1444.0, 914.0), at(1444.0 + 224.0 * hp_fraction, 931.0)),
        0.0,
        egui::Color32::from_rgb(190, 34, 38),
    );
    if let Some(error) = error {
        painter.text(
            at(24.0, 18.0),
            egui::Align2::LEFT_TOP,
            error,
            egui::FontId::proportional(13.0 * scale),
            egui::Color32::from_rgb(255, 130, 130),
        );
    }
}

fn save_screenshot(path: &std::path::Path, image: &egui::ColorImage) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let file = std::fs::File::create(path)?;
    let [width, height] = image.resolution();
    let mut encoder = png::Encoder::new(file, width as u32, height as u32);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header()?;
    let mut rgba = Vec::with_capacity(width * height * 4);
    for pixel in image.pixels() {
        rgba.extend_from_slice(&pixel.to_array());
    }
    writer.write_image_data(&rgba)?;
    Ok(())
}
