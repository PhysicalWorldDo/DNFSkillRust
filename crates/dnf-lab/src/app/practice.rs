//! Live keyboard practice and guided playback use the same session.
use super::shortcuts::{Bar, Binding, KEYS};
use super::*;
use dnf_runtime::{Media, Scenario, Session};
use dnf_sim::world::EventKind;
use egui::Key;
use std::{cell::OnceCell, collections::BTreeSet};
#[cfg(test)]
mod tests;

pub(super) struct Practice {
    pub session: Session,
    pub footsteps: footsteps::Footsteps,
    pub guided: bool,
    pub paused: bool,
    pub hits: u32,
    pub net: i64,
    pub last_hit: Option<f64>,
    pub last_wall: Instant,
    pub message: String,
    pub target_type: usize,
    pub spacing: i32,
    start_hp: i64,
    start_brands: u8,
    prepared: bool,
    pub muted: bool,
    charge_loop: Option<(u64, dnf_audio::LoopingCue)>,
    pub dirty: bool,
    ground_snapshot: bool,
    primary: Option<Trigger>,
    directions: commands::Buffer,
    until: f64,
    resources: Arc<ResourceLibrary>,
    drawable_statuses: OnceCell<BTreeSet<SkillKey>>,
    drawable_roar: OnceCell<bool>,
    drawable_dragon: OnceCell<bool>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Trigger {
    Key(Key),
    Mouse,
}
const COMMANDS: [(Key, &str); 7] = [
    (Key::ArrowLeft, "left"),
    (Key::ArrowRight, "right"),
    (Key::ArrowUp, "up"),
    (Key::ArrowDown, "down"),
    (Key::C, "jump"),
    (Key::Z, "linked"),
    (Key::X, "X"),
];
const MODES: [&str; 5] = ["默认沙袋", "活动靶", "锁血靶", "双靶", "空场"];

fn frame_images(lib: &ResourceLibrary, frame: &dnf_script::FrameScript) -> bool {
    !frame.scale.contains(&0.)
        && !frame.images.is_empty()
        && frame.images.iter().all(|image| {
            lib.render_image_frame_shared(&image.path, image.index as usize, 0)
                .is_ok_and(|img| img.rgba.chunks_exact(4).any(|px| px[3] != 0))
        })
}

// The two status families have no actor stages. Check the actual cels of
// each ANI: a visible sibling would also satisfy Library::has_image.
fn status_clip(lib: &ResourceLibrary, clip: &MotionScript, path: &str, count: usize) -> bool {
    if clip.id != path || clip.frames.len() != count {
        return false;
    }
    // The two light tracks end with seven empty frames. Particle tracks
    // have an empty first and last frame. Both Nen frames are drawn.
    let visible = match count {
        2 => 0..2,
        14 => 0..7,
        _ => 1..count - 1,
    };
    clip.frames.iter().enumerate().all(|(i, frame)| {
        let delay = match (count, i) {
            (2, _) => 100.,
            (_, 0) => 30.,
            (14, 7..) => 60.,
            _ if i + 1 == count => 60.,
            _ => 40.,
        };
        if frame.index as usize != i || frame.duration_ms != delay {
            return false;
        }
        if !visible.contains(&i) {
            return frame.images.is_empty();
        }
        frame.alpha > 0. && frame_images(lib, frame)
    })
}

fn status_drawable(media: &Media, lib: &ResourceLibrary, skill: &SkillRecord) -> bool {
    let status = &skill.manifest["live"]["status"];
    let root = |value: &serde_json::Value, count| {
        let name = value["motion"].as_str()?;
        let clip = media.resolve(skill.key(), name)?;
        status_clip(lib, clip, name, count).then_some(clip)
    };
    match status["kind"].as_str() {
        Some("retire") => root(status, 2).is_some_and(|m| m.layers.is_empty()),
        Some("visual") => {
            let effect = &status["effect"];
            let (Some(main), Some(children)) = (root(effect, 14), effect["children"].as_array())
            else {
                return false;
            };
            let counts: &[usize] = match skill.skill {
                41 => &[14, 17, 17, 11],
                42 => &[14, 17, 17, 12, 11],
                _ => return false,
            };
            main.layers.len() == children.len()
                && children.len() == counts.len()
                && children.iter().zip(counts).all(|(child, &count)| {
                    let Some(name) = child.as_str() else {
                        return false;
                    };
                    main.layers.iter().any(|l| {
                        l.clip == name && l.start_frame == 0 && !l.kind.contains("create-draw-only")
                    }) && media
                        .scripts
                        .motion(name)
                        .is_some_and(|m| m.layers.is_empty() && status_clip(lib, m, name, count))
                })
        }
        _ => false,
    }
}

// The resident never enters the actor stages. Validate its own frames, the
// independently registered effects and the static children of both families.
fn roar_drawable(media: &Media, lib: &ResourceLibrary, live: &serde_json::Value) -> bool {
    use scene::roar::{BODY, IDLE};
    let mut pending = vec![IDLE];
    for route in [live, &live["empty"]] {
        let roar = &route["roar"];
        let (Some(body), Some(effects)) = (roar["body"].as_array(), roar["fx"].as_array()) else {
            return false;
        };
        if body.len() != BODY.len() || effects.is_empty() {
            return false;
        }
        for (phase, name) in body.iter().zip(BODY) {
            if phase["motion"] != name {
                return false;
            }
            pending.push(name);
        }
        for effect in effects {
            let Some(name) = effect["motion"].as_str() else {
                return false;
            };
            pending.push(name);
        }
    }
    let mut checked = BTreeSet::new();
    let (mut frames, mut images, mut layers) = (0, 0, 0);
    while let Some(name) = pending.pop() {
        if !checked.insert(name) {
            continue;
        }
        let Some(clip) = media.scripts.motion(name) else {
            return false;
        };
        let resident = name == IDLE || BODY.contains(&name);
        if clip.id != name || clip.frames.is_empty() {
            return false;
        }
        for (i, f) in clip.frames.iter().enumerate() {
            if f.index as usize != i || f.duration_ms <= 0. || (resident && f.images.is_empty()) {
                return false;
            }
            frames += 1;
            for image in &f.images {
                images += 1;
                let Ok(img) = lib.render_image_frame_shared(&image.path, image.index as usize, 0)
                else {
                    return false;
                };
                // Both smoke tracks end with the same three fully transparent
                // source images. They still have to decode successfully.
                let fade = (name.ends_with("/terribleroarwaveroofsmoke.ani")
                    || name.ends_with("/terribleroarwaveroofstart_02.ani"))
                    && (18..=20).contains(&i)
                    && image.path == "Common/CommonEffect/Smoke/Smoke02.img"
                    && image.index as usize == i + 5;
                if f.alpha <= 0.
                    || f.scale.contains(&0.)
                    || (!fade && !img.rgba.chunks_exact(4).any(|px| px[3] != 0))
                {
                    return false;
                }
            }
        }
        for layer in &clip.layers {
            if layer.kind != "none-effect-add" || layer.start_frame as usize >= clip.frames.len() {
                return false;
            }
            layers += 1;
            pending.push(&layer.clip);
        }
    }
    // 7142's two routes share this closure. 142 frames intentionally have
    // no IMG. A missing static link or cel must not look like an empty one.
    (checked.len(), frames, images, layers) == (50, 669, 527, 35)
}

// Both verified rooms reuse the resident's stay ANI for approach and return.
// Its breath has two attached layers, not an independently spawned effect.
fn dragon_drawable(media: &Media, lib: &ResourceLibrary, live: &serde_json::Value) -> bool {
    let body = &live["dragon"]["body"];
    let (Some(stay), Some(breath)) = (body[0]["motion"].as_str(), body[1]["motion"].as_str())
    else {
        return false;
    };
    for room in [live, &live["empty"]] {
        let Some(phases) = room["dragon"]["body"].as_array() else {
            return false;
        };
        if !phases
            .iter()
            .map(|p| p["motion"].as_str())
            .eq([Some(stay), Some(breath), Some(stay)])
        {
            return false;
        }
    }
    let Some((dir, _)) = breath.rsplit_once('/') else {
        return false;
    };
    let layers = [
        format!("{dir}/dragonbreath_eff01.ani"),
        format!("{dir}/dragonbreath_eff02.ani"),
    ];
    let tracks = [
        (stay, 8),
        (breath, 10),
        (layers[0].as_str(), 9),
        (layers[1].as_str(), 9),
    ];
    for (path, count) in tracks {
        let Some(clip) = media.scripts.motion(path) else {
            return false;
        };
        if clip.id != path || clip.frames.len() != count {
            return false;
        }
        if path == breath {
            if clip.layers.len() != layers.len()
                || !layers.iter().all(|name| {
                    clip.layers.iter().any(|l| {
                        l.clip == *name && l.start_frame == 0 && l.kind == "none-effect-add"
                    })
                })
            {
                return false;
            }
        } else if !clip.layers.is_empty() {
            return false;
        }
        for (i, frame) in clip.frames.iter().enumerate() {
            let ms = if path != stay && i < 4 { 40. } else { 80. };
            if frame.index as usize != i || frame.duration_ms != ms {
                return false;
            }
            // Each child ends on an empty cel. Eff01 starts transparent but
            // still references a real sprite that must decode.
            if count == 9 && i == 8 {
                if !frame.images.is_empty() {
                    return false;
                }
            } else if !frame_images(lib, frame)
                || (frame.alpha <= 0. && !(path == layers[0] && i == 0))
            {
                return false;
            }
        }
    }
    true
}

impl Practice {
    #[cfg(test)]
    pub fn load(root: &std::path::Path, key: SkillKey, variant: u32) -> Result<Self> {
        Self::load_with_library(key, variant, Arc::new(test_library(root)))
    }

    pub fn set_resources(&mut self, resources: Arc<ResourceLibrary>) {
        self.resources = resources;
        self.drawable_roar.take();
        self.drawable_dragon.take();
        self.drawable_statuses.take();
        self.dirty = true;
    }

    pub fn load_with_library(
        key: SkillKey,
        variant: u32,
        resources: Arc<ResourceLibrary>,
    ) -> Result<Self> {
        anyhow::ensure!(Binding { key, variant }.playable(), "{key} 尚无对应试炼");
        let media = Arc::new(Media::embedded().context("读取内嵌职业脚本")?);
        let scenario = Scenario::new(key, variant)?;
        let session = Session::new(media, scenario)?;
        let mut p = Self {
            session,
            footsteps: Default::default(),
            guided: false,
            paused: false,
            hits: 0,
            net: 0,
            last_hit: None,
            last_wall: Instant::now(),
            message: String::new(),
            until: 0.,
            target_type: 0,
            spacing: 100,
            start_hp: 10_000,
            start_brands: 5,
            prepared: true,
            muted: false,
            charge_loop: None,
            dirty: true,
            ground_snapshot: false,
            primary: None,
            directions: Default::default(),
            resources,
            drawable_statuses: OnceCell::new(),
            drawable_roar: OnceCell::new(),
            drawable_dragon: OnceCell::new(),
        };
        if let Ok(value) = std::env::var("DNF_LAB_TARGET_X")
            && let Ok(dx) = value.parse::<i32>()
        {
            p.spacing = dx.clamp(-400, 600);
        }
        if std::env::var_os("DNF_LAB_SCREENSHOT").is_some()
            && let Ok(keys) = std::env::var("DNF_LAB_GROUND")
        {
            let elapsed = std::env::var("DNF_LAB_ROOM_MS")
                .ok()
                .and_then(|t| t.parse().ok())
                .unwrap_or(0.);
            p.ground_capture(&keys, elapsed)?;
        } else if let Ok(value) = std::env::var("DNF_LAB_TRIAL_MS")
            && let Ok(ms) = value.parse::<f64>()
        {
            p.restart(true)?;
            p.session.play_to(ms.clamp(0., 60000.));
            p.paused = true;
            p.consume(None, None);
        } else {
            p.restart(std::env::var_os("DNF_LAB_AUTOPLAY").is_some())?;
        }
        Ok(p)
    }
    /// A reproducible frame for offline visual checks, including independent
    /// stance layers and the dust left at earlier world coordinates.
    fn ground_capture(&mut self, keys: &str, mut ms: f64) -> Result<()> {
        anyhow::ensure!(
            ms.is_finite() && (0.0..=60_000.).contains(&ms),
            "无效的动作截图时间"
        );
        self.target_type = 4;
        self.restart(false)?;
        if keys != "rest" {
            for key in keys.split(',').map(str::trim) {
                anyhow::ensure!(
                    matches!(key, "left" | "right" | "down" | "up"),
                    "无效的方向键 {key}"
                );
                if self.session.world().held(key) {
                    self.session.input(key, false);
                }
                self.session.input(key, true);
            }
        }
        while ms > 0. {
            let dt = ms.min(19.5);
            self.advance_manual(dt);
            ms -= dt;
        }
        self.ground_snapshot = true;
        Ok(())
    }
    fn advance_manual(&mut self, dt: f64) -> bool {
        let before = self.session.world().now();
        let from = self.session.world().actor().pose;
        self.session.advance(dt);
        self.footsteps.advance(&self.session, before, from)
    }
    pub fn selected(&self) -> &'static SkillRecord {
        six_profession_catalog()
            .find(self.session.world().selection().key)
            .expect("valid selection")
    }
    pub fn variant(&self) -> u32 {
        self.session.world().selection().variant
    }
    pub fn supports(&self, binding: Binding) -> bool {
        if !binding.playable() {
            return false;
        }
        let media = self.session.media();
        let s = binding.skill();
        if !media.scripts.skills.contains_key(&binding.key) {
            return false;
        }
        if s.is_legacy() {
            return true;
        }
        if !shortcuts::standalone(s) {
            return shortcuts::demo_source(s, binding.variant)
                .is_some_and(|active| self.supports(Binding::default_for(active)));
        }
        // A local installation can have the catalog before all the scripts.
        // Require the body clips for this exact variant as well as its rule.
        let live = &s.manifest["live"];
        let route = if live.is_array() {
            &live[binding.variant as usize]
        } else {
            live
        };
        if binding.key == scene::roar::KEY {
            return *self
                .drawable_roar
                .get_or_init(|| roar_drawable(media, &self.resources, route));
        }
        if binding.key == SkillKey::new(12, 4, 129) {
            return *self
                .drawable_dragon
                .get_or_init(|| dragon_drawable(media, &self.resources, route));
        }
        if route.get("status").is_some() {
            // Decode once per installation, outside the menu redraw and key
            // repeat paths. Keep only the result, not a second image cache.
            return self
                .drawable_statuses
                .get_or_init(|| {
                    six_profession_catalog()
                        .skills()
                        .filter(|skill| status_drawable(media, &self.resources, skill))
                        .map(SkillRecord::key)
                        .collect()
                })
                .contains(&binding.key);
        }
        use dnf_sim::media::Library;
        let drawable = |layer: &serde_json::Value| {
            layer["motion"].as_str().is_some_and(|name| {
                media.has_image(binding.key, name)
                    && media.resolve(binding.key, name).is_some_and(|motion| {
                        layer["frame"].as_u64().unwrap_or(0) < motion.frames.len() as u64
                    })
            })
        };
        // The ring has no actor clip. Its effect and object tracks must
        // resolve independently before exposing the original shortcut.
        if let Some(circles) = route["ring"]["circles"].as_array() {
            return drawable(&route["ring"]["effect"])
                && !circles.is_empty()
                && circles.iter().all(|circle| {
                    drawable(circle)
                        && circle["layers"]
                            .as_array()
                            .is_some_and(|layers| layers.iter().all(drawable))
                });
        }
        if let Some(bodies) = route["rx_visuals"].as_array()
            && (bodies.is_empty() || !bodies.iter().all(drawable))
        {
            return false;
        }
        if let Some(objects) = route["delegated"]["objects"].as_array() {
            let loaded = objects.iter().all(|o| {
                o["motion"]
                    .as_str()
                    .is_some_and(|name| media.resolve(binding.key, name).is_some())
            });
            if !loaded {
                return false;
            }
            // Binding::playable has already verified the team and the links
            // to its children. These bodies draw separately from the collision
            // objects. A partial local installation must have every body.
            let controller = &route["delegated"];
            if let Some(team) = controller["summon_visuals"]
                .as_array()
                .or_else(|| controller["rx_visuals"].as_array())
                // RX-60 reuses a resident HS-1. The 22214 timer has no
                // sprite, so check both resident clips in this installation.
                .or_else(|| controller["hs1"]["body"].as_array())
            {
                return !team.is_empty() && team.iter().all(drawable);
            }
            return objects.iter().any(|o| {
                o["motion_end"].as_f64() != Some(0.)
                    && o["motion"]
                        .as_str()
                        .is_some_and(|name| media.has_image(binding.key, name))
            });
        }
        route["stages"].as_array().is_some_and(|stages| {
            !stages.is_empty()
                && stages.iter().all(|stage| {
                    stage["motion"]
                        .as_str()
                        .and_then(|name| media.resolve(binding.key, name))
                        .is_some_and(|motion| {
                            stage["frame"].as_u64().unwrap_or(0) < motion.frames.len() as u64
                        })
                })
        })
    }
    pub fn enter(&mut self, key: SkillKey, v: u32, guided: bool) -> Result<()> {
        let s = six_profession_catalog().find(key).context("找不到技能")?;
        let selected = Binding { key, variant: v };
        anyhow::ensure!(self.supports(selected), "{key} 尚无对应试炼或缺少本地动作");
        // Each demonstration can adjust the world on creation (e.g. knock
        // down the fighter for Quick Rebound, or exclude the buff on test).
        // Create manual worlds with a stable profession baseline and only
        // then select the user's shortcut, just like a mid-session switch.
        let manual = !guided && shortcuts::standalone(s);
        let mut scene = if manual {
            let base = if s.is_legacy() {
                Bar::preset(key.profession())
                    .primary()
                    .context("该职业暂无可用的主动技能")?
            } else {
                selected
            };
            let mut scene = Scenario::new(base.key, base.variant)?;
            scene.options = serde_json::json!({"variant":base.variant,"hp":self.start_hp});
            if key.job == 0 && key.branch >= 2 {
                scene.options["prepared"] = self.prepared.into();
                if key.branch == 4 {
                    scene.options["brands"] = self.start_brands.into();
                }
            }
            scene
        } else {
            Scenario::new(key, v)?
        };
        if !guided {
            scene.options["unlimitedMp"] = true.into();
            scene.options["unlimitedCubes"] = true.into();
        }
        if !guided || self.target_type != 0 || self.spacing != 100 {
            use serde_json::json;
            let dx = self.spacing;
            scene.options["targets"] = match self.target_type {
                1 => json!([{"dx":dx,"mode":"mobile"}]),
                2 => json!([{"dx":dx,"mode":"lock"}]),
                3 => json!([{"dx":dx},{"dx":dx+180,"dy":12}]),
                4 => json!([]),
                _ => json!([{"dx":dx}]),
            };
        }
        let mut session = Session::new(self.session.media().clone(), scene)?;
        if manual {
            anyhow::ensure!(
                session.select(key, v),
                "无法选择 {key} 的第 {} 种形态",
                v + 1
            );
        }
        self.release();
        self.session = session;
        self.footsteps = Default::default();
        self.hits = 0;
        self.net = 0;
        self.last_hit = None;
        self.message.clear();
        self.guided = guided;
        self.paused = false;
        self.dirty = true;
        if guided {
            self.session.play_to(0.);
        }
        self.last_wall = Instant::now();
        Ok(())
    }
    pub fn restart(&mut self, guided: bool) -> Result<()> {
        self.enter(self.selected().key(), self.variant(), guided)
    }
    pub fn release(&mut self) {
        self.charge_loop = None;
        self.primary = None;
        self.directions = Default::default();
        if self.guided {
            return;
        }
        self.session.clear_taps();
        for key in COMMANDS.iter().map(|(_, name)| *name).chain(["shift", "A"]) {
            if self.session.world().held(key) {
                self.session.input(key, false);
                self.dirty = true;
            }
        }
    }
    pub fn notify(&mut self, msg: &str) {
        self.message = msg.into();
        self.until = self.session.world().time() + 1500.;
    }
    pub fn contact_summary(&self) -> Option<String> {
        (!self.selected().is_legacy()).then(|| format!("{} 次接触     伤害待核", self.hits))
    }
    fn charging_cast(&self) -> Option<u64> {
        let w = self.session.world();
        let track = w.active()?;
        let (point, _) = track.stage.hold?;
        // The pose crosses the hold point when the charge caps even if
        // the physical key stays down.
        (!self.paused
            && !self.muted
            && w.held("A")
            && track.held > 0.
            && !point.reached(track.elapsed, track.limit))
        .then_some(track.origin.cast)
    }
    fn consume(&mut self, resources: Option<&ResourceLibrary>, audio: Option<&AudioEngine>) {
        // One redraw may drain both the start of a loop and its interruption.
        let charging = self.charging_cast();
        if self
            .charge_loop
            .as_ref()
            .is_some_and(|(cast, _)| Some(*cast) != charging || audio.is_none())
        {
            if std::env::var_os("DNF_LAB_TRACE").is_some() {
                eprintln!("charge loop stopped at {} ms", self.session.world().time());
            }
            self.charge_loop = None;
        }
        // Observed trials record geometry independently of damage settlement.
        // The original trials count writes, including periodic damage.
        let contacts_only = !self.selected().is_legacy();
        for e in self.session.drain_events() {
            match e.kind {
                EventKind::Accept { .. } if contacts_only => {
                    self.hits += 1;
                    self.last_hit = Some(e.time);
                }
                EventKind::Write { net, .. } if !contacts_only => {
                    self.hits += 1;
                    self.net += net;
                    self.last_hit = Some(e.time);
                }
                EventKind::RejectCast { reason } => self.notify(match reason {
                    "noTarget" | "target" => "范围内没有目标",
                    "missingTarget" => "此演练需要目标，按 F1 选择沙袋",
                    "roarPreset" => "请朝右站定，等疯熊回到待机状态",
                    "dragonPreset" => "请朝右站定，等阿斯特拉飞回原位",
                    "roarTarget" | "dragonTarget" => "按 F1 选择空场，或将默认沙袋距离设为 100",
                    "busy" => "当前动作尚未结束",
                    "cooldown" => "冷却中",
                    "mp" => "MP 不足",
                    "hp" => "HP 不足",
                    "cubes" => "无色小晶块不足",
                    "midairOnly" => "需要先按 C 跳起",
                    "airborne" | "groundOnly" => "请落地后施放",
                    "level" => "未学习此技能",
                    "dashOnly" => "先按 Z 或在奔跑时按 X 发动冲刺攻击",
                    "dead" => "角色已倒下，按 F5 重置",
                    "muscleShift" => "柔化次数不足",
                    "weapon" => "当前武器不满足要求",
                    "先按 Q 模拟倒地" => "先按 Z 模拟倒地",
                    "先按 Q 后跳" => "先按 Z 后跳",
                    "先按 Q 进入流心" => "先按 Z 进入流心",
                    "需要血之狂暴，开启角色设置中的前置状态" => {
                        "请先施放血之狂暴"
                    }
                    "spirit" => "需要幻鬼在场",
                    "trigger" => "此形态由剑术命中触发，按 Z 使出鬼连牙",
                    "brands" => "波动刻印不足",
                    "wave" => "请先开启杀意波动",
                    "rift" => "请在裂隙形成后追加关联技",
                    "field" => "需要尚未引爆的火焰裂缝",
                    "pvp" => "当前决斗场状态下无法使用",
                    "variant" => "此形态无法使用该关联技",
                    "chain" => "未配置可用的连招",
                    "unverifiedInput" => "此职业暂未开放该操作，按 K 查看可试炼的技能",
                    "missingMotion" | "missingTable" => "缺少此招式所需的本地动作或攻击数据",
                    "state" | "window" | "stance" => "当前状态无法施放，按 K 查看技能条件",
                    _ => reason,
                }),
                EventKind::Voice {
                    actual, file, gain, ..
                } if !self.muted => {
                    if std::env::var_os("DNF_LAB_TRACE").is_some() {
                        eprintln!(
                            "{} cast {} at {} ms, cue {actual} {file}, charging {charging:?}",
                            e.skill, e.cast, e.time
                        );
                    }
                    if let (Some(lib), Some(audio)) = (resources, audio)
                        && let Some((data, _)) = lib.find_audio(&file)
                    {
                        if actual == "SACRI_LOOP" && e.skill == SkillKey::new(0, 3, 23) {
                            if charging == Some(e.cast) {
                                self.charge_loop = audio
                                    .play_loop(data.to_vec(), gain)
                                    .inspect_err(|err| eprintln!("Cannot play {file}: {err}"))
                                    .ok()
                                    .map(|cue| (e.cast, cue));
                            }
                        } else {
                            let _ = audio.play_cue(data.to_vec(), gain);
                        }
                    }
                }
                EventKind::Missing { kind_name, name }
                    if std::env::var_os("DNF_LAB_TRACE").is_some() =>
                {
                    eprintln!("{} missing {kind_name} {name}", e.skill);
                }
                _ => {}
            }
        }
    }
    pub fn press(&mut self, bar: &Bar, slot: usize, trigger: Trigger) -> Result<()> {
        self.directions = Default::default();
        let Some(b) = bar.slots.get(slot).copied().flatten() else {
            self.notify("空技能格，按 K 拖入技能");
            return Ok(());
        };
        self.cast(bar, b, trigger)
    }
    // A completed demo also sets paused. Its next input may start free
    // practice, whereas a mid-demo F4 pause must keep the current scene.
    fn input_paused(&self) -> bool {
        self.paused && (!self.guided || self.session.world().time() < self.session.scene().until)
    }
    fn cast(&mut self, bar: &Bar, b: Binding, trigger: Trigger) -> Result<()> {
        anyhow::ensure!(
            bar.profession == self.selected().key().profession()
                && b.valid_for(bar.profession)
                && self.supports(b),
            "技能不适用于当前试炼"
        );
        if self.input_paused() {
            self.notify("已暂停，按 F4 继续");
            return Ok(());
        }
        if self.guided {
            self.enter(b.key, b.variant, false)?;
        }
        if b.key.id == 452
            && b.skill().is_legacy()
            && !bar.chain.is_empty()
            && self
                .session
                .world()
                .chain()
                .is_none_or(|(order, _)| order != bar.chain)
        {
            self.session.configure_chain(&bar.chain, 1500.)?;
        }
        if self.session.press_skill(b.key, b.variant) {
            self.primary = Some(trigger);
            self.message.clear();
        }
        self.dirty = true;
        Ok(())
    }
    pub fn lift(&mut self, trigger: Trigger) {
        if self.primary == Some(trigger) {
            self.charge_loop = None;
            self.session.input("A", false);
            self.primary = None;
            self.dirty = true;
        }
    }
    fn keyboard(&mut self, i: &egui::InputState, bar: &Bar) -> Result<()> {
        if !i.pointer.primary_down() {
            self.lift(Trigger::Mouse);
        }
        if !self.guided && !self.paused && self.session.world().held("shift") != i.modifiers.shift {
            self.session.input("shift", i.modifiers.shift);
            self.dirty = true;
        }
        // Process transitions in order. A tap or even a double tap can fit
        // between redraws while textures for a new skill are loading.
        for event in &i.events {
            let egui::Event::Key {
                key,
                pressed,
                repeat: false,
                modifiers,
                ..
            } = *event
            else {
                continue;
            };
            if pressed && (modifiers.alt || modifiers.command || modifiers.ctrl) {
                self.directions = Default::default();
                continue;
            }
            match (key, pressed) {
                (Key::Backspace, true) if !self.guided => {
                    self.directions = Default::default();
                    self.session.refresh_cooldowns();
                    self.notify("技能冷却已刷新");
                    self.dirty = true;
                    continue;
                }
                (Key::F5, true) => {
                    self.restart(false)?;
                    continue;
                }
                (Key::F3, true) => {
                    self.restart(true)?;
                    continue;
                }
                (Key::F4, true) => {
                    self.paused = !self.paused;
                    self.release();
                    continue;
                }
                (_, true) if self.input_paused() => continue,
                (Key::V, true) if !shortcuts::standalone(self.selected()) => {
                    self.directions = Default::default();
                    if self.guided {
                        self.restart(false)?;
                    }
                    if !self.paused && self.session.input("A", true) {
                        self.primary = Some(Trigger::Key(key));
                        self.dirty = true;
                    } else if self.primary.is_none() && !self.guided {
                        self.session.input("A", false);
                    }
                    continue;
                }
                (Key::V, false) => {
                    self.lift(Trigger::Key(key));
                    continue;
                }
                _ => {}
            }
            if matches!(key, Key::Space | Key::Z | Key::X | Key::C) {
                let trigger = Trigger::Key(key);
                if !pressed {
                    self.lift(trigger);
                } else {
                    if self.guided {
                        self.restart(false)?;
                    }
                    // Consume the sequence even on rejection. Never issue a
                    // second attack, jump or link for the same button press.
                    let dirs = std::mem::take(&mut self.directions);
                    if let Some(binding) = dirs.resolve(key, i.time, self.session.world(), bar) {
                        self.cast(bar, binding, trigger)?;
                        continue;
                    }
                }
            }
            if let Some(slot) = KEYS.iter().position(|&k| k == key) {
                if pressed {
                    self.press(bar, slot, Trigger::Key(key))?;
                } else {
                    self.lift(Trigger::Key(key));
                }
            } else if let Some(&(_, command)) = COMMANDS.iter().find(|(k, _)| *k == key) {
                if self.guided && pressed {
                    self.restart(false)?;
                }
                if !self.paused && !self.guided && self.session.world().held(command) != pressed {
                    if pressed {
                        self.directions.direction(key, i.time);
                    }
                    self.session.input(command, pressed);
                    self.dirty = true;
                }
            } else if pressed {
                self.directions = Default::default();
            }
        }
        Ok(())
    }
    pub fn tick(
        &mut self,
        ui: &egui::Ui,
        enabled: bool,
        gpu_playback: bool,
        bar: &Bar,
        resources: &ResourceLibrary,
        audio: Option<&AudioEngine>,
    ) -> Result<bool> {
        if self.ground_snapshot {
            return Ok(false);
        }
        let now = Instant::now();
        let dt = (now - self.last_wall).as_secs_f64().min(0.20) * 1000.;
        self.last_wall = now;
        if !enabled {
            self.release();
            return Ok(false);
        }
        let keyboard = ui.input(|i| i.focused) && !ui.ctx().egui_wants_keyboard_input();
        if keyboard {
            ui.input(|i| self.keyboard(i, bar))?;
        } else if !self.guided {
            self.release();
        }
        let mut dirty = std::mem::take(&mut self.dirty);
        if !self.paused {
            let w = self.session.world();
            let active = w.active().is_some()
                || !w.effects().is_empty()
                || !w.objects().is_empty()
                || w.actor().gait.moving()
                || self.last_hit.is_some_and(|t| w.now() - t < 180.);
            let before = w.now();
            if self.guided {
                let until = self.session.scene().until;
                let at = (self.session.world().time() + dt).min(until);
                self.session.play_to(at);
                if at >= until {
                    self.paused = true;
                }
            } else {
                dirty |= self.advance_manual(dt);
            }
            let w = self.session.world();
            // Rest-pose children have their own frame boundaries. Their
            // animation must continue even if the NPC clock is frozen.
            dirty |= w.now() != before
                && (active
                    || w.targets().is_empty()
                    || w.has("thirst")
                    || w.has("frenzy")
                    || ((before - w.actor().pose_since) / 120.).floor()
                        != ((w.now() - w.actor().pose_since) / 120.).floor()
                    || w.active().is_some()
                    || !w.objects().is_empty()
                    || !w.effects().is_empty()
                    || w.actor().gait.moving()
                    || w.targets().iter().any(|a| a.pose != a.previous));
            if self.until < w.time() {
                self.message.clear();
            }
            // Keep polling input at the display cadence during motion, even
            // on refreshes between two simulation steps. Only dirty steps
            // rebuild the scene. Retain the timer in the background and at rest.
            if gpu_playback && (active || dirty) && (self.guided || ui.input(|i| i.focused)) {
                ui.ctx().request_repaint();
            } else {
                ui.ctx().request_repaint_after(Duration::from_millis(8));
            }
        }
        self.consume(Some(resources), audio);
        Ok(dirty)
    }
    pub fn controls(&mut self, ui: &mut egui::Ui, bar: &Bar) {
        let s = self.selected();
        ui.heading(&s.name);
        if let Some(command) = hud::command(s) {
            ui.label(command);
        }
        let v = self.variant() as usize;
        let guide = s.controls();
        ui.label(&guide.tags[v]);
        ui.label(hud::note(s, v as u32, bar));
        ui.horizontal_wrapped(|ui| {
            if ui.button("演示  F3").clicked() {
                let _ = self.restart(true);
            }
            if ui.button("重置  F5").clicked() {
                let _ = self.restart(false);
            }
            if ui
                .button(if self.paused {
                    "继续  F4"
                } else {
                    "暂停  F4"
                })
                .clicked()
            {
                self.paused = !self.paused;
                self.release();
            }
        });
        ui.separator();
        let settings = |g: &Self| {
            (
                g.target_type,
                g.spacing,
                g.start_hp,
                g.start_brands,
                g.prepared,
            )
        };
        let before = settings(self);
        egui::ComboBox::from_id_salt("target-kind")
            .selected_text(MODES[self.target_type])
            .show_ui(ui, |ui| {
                for (i, title) in MODES.iter().enumerate() {
                    ui.selectable_value(&mut self.target_type, i, *title);
                }
            });
        ui.add(egui::Slider::new(&mut self.spacing, -400..=600).text("目标距离"));
        if shortcuts::standalone(s) {
            ui.label("自由试炼开场");
            ui.add(egui::Slider::new(&mut self.start_hp, 1..=10000).text("初始 HP"));
            if s.job == 0 && s.branch >= 2 {
                ui.checkbox(&mut self.prepared, "预先开启职业增益");
                if s.branch == 4 && self.prepared {
                    ui.add(egui::Slider::new(&mut self.start_brands, 0..=5).text("初始刻印"));
                }
            }
        }
        if before != settings(self) {
            let _ = self.restart(false);
        }
        if ui.checkbox(&mut self.muted, "静音").changed() && self.muted {
            self.charge_loop = None;
        }
        ui.separator();
        let w = self.session.world();
        let a = w.actor();
        let mp = if w.unlimited_mp() {
            "无限".to_owned()
        } else {
            a.mp.to_string()
        };
        ui.label(format!(
            "HP {}    MP {mp}    无色 {}",
            a.hp,
            hud::cube_count(w)
        ));
        if !self.guided {
            ui.label("Backspace（退格键）刷新全部技能冷却");
        }
        ui.label(format!(
            "坐标 {:.0}, {:.0}, {:.0}    攻速 {:.1}%",
            a.pose.x, a.pose.y, a.pose.z, a.speed
        ));
        let result = self
            .contact_summary()
            .unwrap_or_else(|| format!("{} 次命中    扣血 {}", self.hits, self.net));
        ui.label(format!("{result}    增益 {} 项", w.buffs().len()));
        if s.job == 0 && s.branch == 4 {
            ui.label(format!("波动刻印  {:.0} / 5", w.var("brands")));
        }
        if let Some(t) = w.active() {
            ui.label(format!("{}   第 {} 帧", t.stage.name, t.frame));
        }
        if self.guided {
            let mut ms = w.time();
            if ui
                .add(egui::Slider::new(&mut ms, 0.0..=self.session.scene().until).text("毫秒"))
                .changed()
            {
                self.session.reset();
                self.hits = 0;
                self.net = 0;
                self.last_hit = None;
                self.session.play_to(ms);
                self.consume(None, None);
                self.dirty = true;
                self.paused = true;
            }
        }
    }
}
