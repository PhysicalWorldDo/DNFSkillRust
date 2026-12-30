//! The room and the skill page share one strip of live shortcut slots.
mod emblems;
pub(super) mod infighter_damage;
mod infighter_icons;

use super::{
    keybind::Keymap,
    practice::{Practice, Trigger},
    shortcuts::{Bar, Binding},
    *,
};
use egui::{
    Align2, Color32 as Color, FontId, Key, Painter, Pos2, Rect, Sense, Stroke, StrokeKind, pos2,
    vec2,
};
use std::collections::HashMap;

pub(super) const GOLD: Color = Color::from_rgb(250, 211, 135);
pub(super) const BRASS: Color = Color::from_rgb(149, 116, 70);
pub(super) const PAPER: Color = Color::from_rgb(244, 238, 223);
pub(super) const MUTED: Color = Color::from_rgb(173, 184, 197);
pub(super) const SKY: Color = Color::from_rgb(129, 207, 239);
pub(super) const INK: Color = Color::from_rgb(21, 24, 32);
const GLASS: Color = Color::from_rgba_premultiplied(13, 16, 21, 232);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum IconTone {
    Normal,
    Charged,
    Disabled,
}

impl IconTone {
    fn apply(self, rgba: &mut [u8]) {
        match self {
            Self::Normal => {}
            Self::Charged => infighter_icons::tint(rgba),
            Self::Disabled => {
                // Linear fit to the captured S slot in K197/198, checked
                // against K204/205. Leave the frame and shortcut text alone.
                for p in rgba.chunks_exact_mut(4).filter(|p| p[3] != 0) {
                    let luma = 0.299 * p[0] as f32 + 0.587 * p[1] as f32 + 0.114 * p[2] as f32;
                    p[..3].fill((0.729 * luma).round() as u8);
                }
            }
        }
    }
}

#[derive(Default)]
pub(super) struct Icons {
    atlases: HashMap<&'static str, Option<dnf_assets::img::ImgFile>>,
    textures: HashMap<(&'static str, u32, IconTone), Option<egui::TextureHandle>>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remapped_instructions_resolve_each_original_token_once() {
        let mut keys = Keymap::default();
        assert!(keys.bind(Key::X, Key::C));
        assert!(keys.bind(Key::Z, Key::A));
        assert!(keys.bind(Key::ArrowDown, Key::S));
        assert!(keys.bind(Key::V, Key::PageUp));
        assert_eq!(
            rewrite_inputs("A → Q，↓ + C，连按 X", &keys, Some("X")),
            "X → A，S + X，连按 C"
        );
        assert_eq!(
            input_text("V 演练，按住 ↓ + C，Z 转身。VP2 X-1 G-X C4 B.C MAX", &keys),
            "PgUp 演练，按住 S + X，A 转身。VP2 X-1 G-X C4 B.C MAX"
        );
        assert_eq!(
            commands::label(SkillKey::new(0, 1, 17), &keys).as_deref(),
            Some("X 跳起后连按 C")
        );
        let skill = six_profession_catalog()
            .find(SkillKey::new(3, 1, 55))
            .unwrap();
        let mut bar = Bar::preset(skill.key().profession());
        bar.bind(7, Binding::default_for(skill));
        let instructions = note(skill, 0, &bar, &keys);
        assert!(instructions.contains("攻击键（C）或技能键（Z）"));
        assert!(instructions.contains("跳跃键（X）"));
    }

    #[test]
    fn hellbenter_shortcut_counts_down_the_sword_without_resetting_cooldown() {
        let root = resource_root();
        if !have_test_packs(&root) {
            return;
        }
        let key = SkillKey::new(0, 3, 85);
        let mut game = Practice::load(&root, key, 0).unwrap();
        let mut bar = Bar::preset(key.profession());
        bar.bind(5, Binding { key, variant: 0 });
        let trigger = Trigger::Key(egui::Key::Y);
        game.press(&bar, 5, trigger).unwrap();
        game.lift(trigger);
        assert_eq!(hellbenter_seconds(game.session.world(), key), None);
        game.session.advance(1000.);
        let world = game.session.world();
        let ready = world.ready_at(key.id).unwrap();
        let seconds = hellbenter_seconds(world, key).unwrap();
        assert!(seconds > 0 && f64::from(seconds) * 1000. < world.cooldown(key.id));
        assert_eq!(hellbenter_seconds(world, SkillKey::new(1, 2, 85)), None);
        assert_eq!(hellbenter_seconds(world, SkillKey::new(0, 3, 103)), None);
        game.session.advance(1000.);
        assert_eq!(
            hellbenter_seconds(game.session.world(), key),
            Some(seconds - 1)
        );
        game.press(&bar, 5, trigger).unwrap();
        game.lift(trigger);
        assert_eq!(hellbenter_seconds(game.session.world(), key), None);
        assert_eq!(game.session.world().ready_at(key.id), Some(ready));
    }

    #[test]
    fn shared_skills_get_distinct_cached_icons_even_without_the_optional_atlases() {
        let root = resource_root();
        if !have_test_packs(&root) {
            return;
        }
        let lib = test_library(&root);
        let ctx = egui::Context::default();
        let mut icons = Icons::default();
        let mut ids = std::collections::HashSet::new();
        let mut count = 0;
        for s in dnf_skills::catalog::legacy_catalog().skills() {
            if s.icon.0.contains("/Effect/") {
                continue;
            }
            icons.atlases.insert(&s.icon.0, None);
            let id = icons
                .get(&ctx, &lib, s)
                .unwrap_or_else(|| panic!("{}", s.name));
            ids.insert(id);
            count += 1;
        }
        assert_eq!(count, 72);
        assert_eq!(ids.len(), 12);
        assert_eq!(icons.textures.len(), ids.len());
    }

    #[test]
    fn every_legacy_skill_has_a_visible_icon_in_the_page_and_shortcut_bar() {
        let root = resource_root();
        if !have_test_packs(&root) {
            return;
        }
        let lib = test_library(&root);
        let ctx = egui::Context::default();
        let mut icons = Icons::default();
        let mut visible = 0;
        let mut missing = Vec::new();
        for s in dnf_skills::catalog::legacy_catalog().skills() {
            if icons.get(&ctx, &lib, s).is_some() {
                visible += 1;
                assert!(icons.get(&ctx, &lib, s).is_some());
            } else {
                missing.push(s.key());
            }
        }
        eprintln!("decoded {visible} skill references");
        assert!(missing.is_empty(), "{missing:?}");
        assert_eq!(visible, 331);
        assert_eq!(icons.atlases.len(), 4);
    }
}

impl Icons {
    fn get(
        &mut self,
        ctx: &egui::Context,
        lib: &ResourceLibrary,
        skill: &'static SkillRecord,
    ) -> Option<egui::TextureId> {
        self.texture(ctx, lib, &skill.icon.0, skill.icon.1, IconTone::Normal)
    }

    fn texture(
        &mut self,
        ctx: &egui::Context,
        lib: &ResourceLibrary,
        path: &'static str,
        index: u32,
        tone: IconTone,
    ) -> Option<egui::TextureId> {
        self.textures
            .entry((path, index, tone))
            .or_insert_with(|| {
                // The UI owns its textures. Do not evict cached combat frames for icons.
                let pixels = self
                    .atlases
                    .entry(path)
                    .or_insert_with(|| lib.open_img(path).ok())
                    .as_ref()
                    .and_then(|atlas| atlas.render_frame(index as usize, 0).ok())
                    .filter(|image| image.rgba.chunks_exact(4).any(|p| p[3] > 0))
                    .map(|mut image| {
                        tone.apply(&mut image.rgba);
                        egui::ColorImage::from_rgba_unmultiplied(
                            [image.width as usize, image.height as usize],
                            &image.rgba,
                        )
                    })
                    .or_else(|| emblems::image(path, index))?;
                Some(ctx.load_texture(
                    format!("{path}#{index}:{tone:?}"),
                    pixels,
                    egui::TextureOptions::LINEAR,
                ))
            })
            .as_ref()
            .map(egui::TextureHandle::id)
    }
}

pub(super) struct Board<'a> {
    pub ui: &'a mut egui::Ui,
    pub paint: Painter,
    pub rect: Rect,
    pub scale: f32,
    lib: &'a ResourceLibrary,
    icons: &'a mut Icons,
}

#[derive(Clone, Copy)]
pub(super) enum Action {
    Book,
    Settings,
    Keys,
    Replay,
    Reset,
    Room,
    Pause,
}

#[derive(Clone, Copy)]
pub(super) struct Drag {
    pub binding: Binding,
    pub slot: Option<usize>,
}

pub(super) enum Edit {
    Drop(Drag, usize),
    Clear(usize),
    Pick(usize),
}

pub(super) fn command(s: &SkillRecord, keys: &Keymap) -> Option<String> {
    if !shortcuts::standalone(s) {
        return None;
    }
    super::commands::label(s.key(), keys).map(|input| format!("指令   {input}"))
}

pub(super) fn link(s: &SkillRecord, keys: &Keymap) -> Option<String> {
    let name = s.controls().link.as_ref()?;
    Some(format!("{}  {name}", keys.label(Key::Z)))
}

pub(super) fn input_text(text: &str, keys: &Keymap) -> String {
    rewrite_inputs(text, keys, None)
}

// Only abbreviate on the 54 px skill icons. The hover text, command
// instructions and equipment messages keep the full key name.
pub(super) fn key_cap(label: &str) -> &str {
    match label {
        "左Shift" => "LShf",
        "右Shift" => "RShf",
        "左Ctrl" => "LCtl",
        "右Ctrl" => "RCtl",
        "左Alt" => "LAlt",
        "右Alt" => "RAlt",
        _ => label,
    }
}

// Legacy notes use A for the current skill and Q for its link. Only replace
// original key tokens, never letters in VP1, X-1, or a newly inserted key name.
fn rewrite_inputs(text: &str, keys: &Keymap, legacy_button: Option<&str>) -> String {
    let mut result = String::with_capacity(text.len());
    let part_of_name = |c: char| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.');
    let mut skip_until = 0;
    for (i, ch) in text.char_indices() {
        if i < skip_until {
            continue;
        }
        if ch == 'S'
            && let Some(after) = text[i..].strip_prefix("Shift")
            && !text[..i].chars().next_back().is_some_and(part_of_name)
            && !after.chars().next().is_some_and(part_of_name)
        {
            result.push_str(keys.label(Key::ShiftLeft));
            skip_until = i + "Shift".len();
            continue;
        }
        let rest = &text[i + ch.len_utf8()..];
        if ch.is_ascii_uppercase()
            && (text[..i].chars().next_back().is_some_and(part_of_name)
                || rest.chars().next().is_some_and(part_of_name))
        {
            result.push(ch);
            continue;
        }
        let label = match ch {
            '↑' => keys.label(Key::ArrowUp),
            '↓' => keys.label(Key::ArrowDown),
            // A right arrow between skills or inputs means "then".
            '←' if rest.trim_start().starts_with('+') => keys.label(Key::ArrowLeft),
            '→' if rest.trim_start().starts_with('+') => keys.label(Key::ArrowRight),
            'A' => legacy_button.unwrap_or("A"),
            'Q' if legacy_button.is_none() => "Q",
            'Q' | 'Z' => keys.label(Key::Z),
            'X' => keys.label(Key::X),
            'C' => keys.label(Key::C),
            'V' => keys.label(Key::V),
            _ => {
                result.push(ch);
                continue;
            }
        };
        result.push_str(label);
    }
    result
}

pub(super) fn note(s: &SkillRecord, variant: u32, bar: &Bar, keys: &Keymap) -> String {
    let key = bar.index(s.key());
    let controls = s.controls();
    let raw = controls
        .notes
        .get(variant as usize)
        .or_else(|| controls.notes.first())
        .map_or("", String::as_str);
    if !s.is_legacy() {
        let raw = input_text(raw, keys);
        let mut instructions = if s.is_linked_active() {
            let Some(source) = shortcuts::demo_source(s, variant) else {
                return "未找到对应的主动技能，暂时无法演练。".into();
            };
            // Keep the observed condition even when the owner is supplied
            // separately from the human-readable description.
            let demo = keys.label(Key::V);
            if raw.contains(&source.name) {
                format!("按 {demo} {}", raw.replacen('。', "。\n", 1))
            } else {
                format!("按 {demo} 通过「{}」演练。\n{raw}", source.name)
            }
        } else if let Some(rest) = raw.strip_prefix("按技能键施放。") {
            let input = match key {
                Some(i) => format!("按 {} 施放。", keys.slot_label(i)),
                None if command(s, keys).is_some() => "输入指令或配栏施放。".to_owned(),
                None => "配栏后按对应快捷键施放。".to_owned(),
            };
            format!("{input}\n{rest}")
        } else {
            raw.replacen('。', "。\n", 1)
        };
        for (name, button) in [
            ("攻击键", Some(keys.label(Key::X))),
            ("跳跃键", Some(keys.label(Key::C))),
            ("技能键", key.map(|i| keys.slot_label(i))),
        ] {
            if let Some(button) = button
                && instructions.contains(name)
            {
                instructions = instructions.replace(name, &format!("{name}（{button}）"));
            }
        }
        return if (s.job, s.branch) == (14, 5) {
            format!(
                "{}\n已接入的攻击段按试炼属性结算，数值待实机复核。",
                instructions.trim()
            )
        } else {
            format!("{}\n仅统计接触次数，伤害待核。", instructions.trim())
        };
    }
    let button = if s.kind == SkillKind::Passive {
        keys.label(Key::V)
    } else {
        key.map_or("技能键", |i| keys.slot_label(i))
    };
    if s.skill == 452 {
        let names = bar
            .chain
            .iter()
            .filter_map(|&id| six_profession_catalog().find(bar.profession.skill(id)))
            .map(|s| s.name.as_str())
            .collect::<Vec<_>>()
            .join(" → ");
        return format!("依次按 {button} 施放，回切间隔 1.5 秒。\n{names}");
    }
    let note = rewrite_inputs(raw, keys, Some(button));
    if s.key() == SkillKey::new(0, 3, 345) && variant == 0 {
        let sword = s.key().profession().skill(85);
        if let Some(input) = bar
            .index(sword)
            .map(|i| keys.slot_label(i).to_owned())
            .or_else(|| super::commands::label(sword, keys))
        {
            return note.replacen("魔狱血刹", &format!("魔狱血刹（{input}）"), 1);
        }
    }
    if !note.contains("角色设置") {
        return note;
    }
    // Keep help in sync with the controls present in the native client.
    note.replace("角色设置可调初始", "F1 可调初始")
        .replace(
            "可在角色设置调节技能等级，重置后对比未开启的伤害。",
            "按 F5 重置后对比未开启时的伤害。",
        )
        .replace(
            "狂战士可在角色设置关闭血气旺盛或猩红之血，对照消耗和血十字。",
            "狂战士可在被动页选择血气旺盛或猩红之血进行对照。",
        )
        .replace(
            "在角色设置调整试学等级，0 按 1 级演示。",
            "0 级按 1 级演示。",
        )
        .replace("角色设置的等级为 0 时试学 1 级。", "0 级时试学 1 级。")
}

pub(super) fn cooldown(ms: f64) -> String {
    if ms >= 1000. {
        format!("{:.0}", (ms / 1000.).ceil())
    } else {
        format!("{:.1}", (ms / 100.).ceil() / 10.)
    }
}

fn hellbenter_seconds(world: &dnf_sim::world::World, key: SkillKey) -> Option<u32> {
    if key != SkillKey::new(0, 3, 85) {
        return None;
    }
    let sword = world.buffs().get("hellbenter")?;
    Some(((sword.until - world.now()) / 1000.).ceil() as u32)
}

pub(super) fn cube_count(world: &dnf_sim::world::World) -> String {
    if world.unlimited_cubes() {
        "无限".to_owned()
    } else {
        world.actor().cubes.to_string()
    }
}

impl Board<'_> {
    fn resource(&self, x: f32, title: &str, value: Option<i64>, max: i64, red: bool) {
        let center = self.at(x, 880.);
        let r = 52. * self.scale;
        let u = (value.unwrap_or(max) as f32 / max.max(1) as f32).clamp(0., 1.);
        let top = center.y + r * (1. - 2. * u);
        let (dark, light) = if red {
            (Color::from_rgb(93, 11, 20), Color::from_rgb(227, 57, 57))
        } else {
            (Color::from_rgb(13, 33, 91), Color::from_rgb(51, 145, 236))
        };
        self.paint
            .circle(center, r + 7. * self.scale, INK, Stroke::new(1.5, BRASS));
        self.paint.circle(
            center,
            r + 2. * self.scale,
            Color::from_rgb(7, 9, 16),
            Stroke::new(1., GOLD),
        );
        let clip = Rect::from_min_max(pos2(center.x - r, top), center + vec2(r, r));
        let fill = self.paint.with_clip_rect(clip);
        fill.circle_filled(center, r, dark);
        for i in 1..=12 {
            let t = i as f32 / 12.;
            fill.circle_filled(
                center - vec2(0.28, 0.4) * r * t,
                r * (1. - 0.68 * t),
                dark.lerp_to_gamma(light, t),
            );
        }
        if u > 0. && u < 1. {
            let dx = (r * r - (top - center.y).powi(2)).max(0.).sqrt();
            self.paint.line_segment(
                [pos2(center.x - dx, top), pos2(center.x + dx, top)],
                Stroke::new(1., light),
            );
        }
        self.paint.circle_filled(
            center - vec2(0.43, 0.53) * r,
            0.1 * r,
            Color::from_white_alpha(68),
        );
        let amount = value.map_or_else(|| "无限".to_owned(), |n| n.to_string());
        for (dy, size, s) in [(-14., 18., title.to_owned()), (10., 21., amount)] {
            let p = center + vec2(0., dy * self.scale);
            self.paint.text(
                p + vec2(1., 1.),
                Align2::CENTER_CENTER,
                &s,
                self.font(size),
                Color::BLACK,
            );
            self.paint
                .text(p, Align2::CENTER_CENTER, s, self.font(size), PAPER);
        }
    }

    pub fn live(&mut self, game: &mut Practice, bar: &Bar, error: Option<&str>) -> Option<Action> {
        let mut action = None;
        let s = game.selected();
        let prof = six_profession_catalog()
            .profession(s.job, s.branch)
            .unwrap();
        let w = game.session.world();
        let a = w.actor();
        let state = if game.paused {
            "已暂停"
        } else if game.guided {
            "演示中"
        } else if w.active().is_some() {
            "动作中"
        } else if s.is_linked_active() {
            "V 联动演练"
        } else if s.kind == SkillKind::Passive && !s.is_legacy() {
            "V 关联演练"
        } else if s.kind == SkillKind::Passive {
            "V 被动对照"
        } else {
            use dnf_sim::world::Gait;
            match a.gait {
                Gait::Walk => "行走",
                Gait::Run => "奔跑",
                Gait::Idle if w.has("thirst") => "嗜血",
                Gait::Idle if w.targets().is_empty() => "职业待机",
                Gait::Idle => "自由试炼",
            }
        };
        self.panel(self.area(22., 22., 472., 100.), GLASS, BRASS);
        self.icon(self.area(40., 40., 64., 64.), s.key());
        let (title_y, skill_y) = if let Some(command) = command(s, &game.keys) {
            self.text(122., 101., fit_size(&command, 18., 354.), SKY, command);
            (43., 73.)
        } else {
            (51., 89.)
        };
        let title = format!("{}   ·   {}", prof.name, input_text(state, &game.keys));
        self.text(122., title_y, fit_size(&title, 24., 354.), GOLD, title);
        let skill_rect = self.area(122., skill_y - 15., 354., 30.);
        self.paint.with_clip_rect(skill_rect).text(
            skill_rect.left_center(),
            Align2::LEFT_CENTER,
            &s.name,
            self.font(21.),
            PAPER,
        );
        if (s.job, s.branch) == (14, 5) {
            game.damage.target_panel(self, w);
        }
        self.panel(self.area(1248., 22., 430., 100.), GLASS, BRASS);
        self.text(
            1268.,
            51.,
            21.,
            PAPER,
            game.contact_summary()
                .unwrap_or_else(|| format!("{} 次命中     扣血  {}", game.hits, game.net)),
        );
        self.text(
            1268.,
            90.,
            18.,
            MUTED,
            format!("无色  {}       增益  {}", cube_count(w), w.buffs().len()),
        );
        let label = if w.targets().is_empty() {
            "放置沙袋"
        } else {
            "切换空场"
        };
        if self.button("room", self.area(1524., 72., 136., 36.), label, false) {
            action = Some(Action::Room);
        }
        self.panel(self.area(488., 823., 724., 114.), GLASS, BRASS);
        self.resource(558., "HP", Some(a.hp), a.max_hp, true);
        self.resource(
            1142.,
            "MP",
            (!w.unlimited_mp()).then_some(a.mp),
            a.max_mp,
            false,
        );
        self.slots(game, bar, false);
        self.panel(self.area(22., 838., 421., 104.), GLASS, BRASS);
        for (i, (title, act)) in [
            ("K  技能页", Action::Book),
            ("F1  设置", Action::Settings),
            ("F2  键位", Action::Keys),
            ("F5  重置", Action::Reset),
        ]
        .into_iter()
        .enumerate()
        {
            if self.button(
                ("left", i),
                self.area(34. + 101. * i as f32, 850., 94., 42.),
                title,
                i == 0,
            ) {
                action = Some(act);
            }
        }
        let [up, left, down, right] = [
            Key::ArrowUp,
            Key::ArrowLeft,
            Key::ArrowDown,
            Key::ArrowRight,
        ]
        .map(|k| game.keys.label(k));
        if [up, left, down, right] == ["↑", "←", "↓", "→"] {
            self.text(42., 918., 18., MUTED, "方向键移动     双击 ← / → 奔跑");
        } else {
            let movement =
                format!("上{up} 左{left} 下{down} 右{right}    双击 {left} / {right} 奔跑");
            self.text(42., 918., fit_size(&movement, 18., 381.), MUTED, movement);
        }
        self.panel(self.area(1257., 838., 421., 104.), GLASS, BRASS);
        if self.button(
            "replay",
            self.area(1271., 850., 190., 42.),
            "F3  技能演示",
            game.guided,
        ) {
            action = Some(Action::Replay);
        }
        if self.button(
            "pause",
            self.area(1473., 850., 190., 42.),
            if game.paused {
                "F4  继续"
            } else {
                "F4  暂停"
            },
            game.paused,
        ) {
            action = Some(Action::Pause);
        }
        let hint = if s.is_legacy() && s.controls().link.is_some() {
            "X 普攻     C 跳跃     Z 关联技"
        } else if s.is_legacy() {
            "X 普攻    C 跳跃    K 查看指令"
        } else if s.is_linked_active() {
            "V 联动演练     K 选择技能"
        } else if s.kind == SkillKind::Passive {
            "V 关联演练     K 选择技能"
        } else {
            "K 查看指令或配置快捷键"
        };
        let hint = input_text(hint, &game.keys);
        self.text(1282., 918., fit_size(&hint, 18., 371.), MUTED, hint);
        let msg = error.unwrap_or(&game.message);
        if !msg.is_empty() {
            let text = self
                .paint
                .layout_no_wrap(msg.to_owned(), self.font(21.), GOLD);
            let rect = Rect::from_center_size(
                self.at(850., 773.),
                text.size() + vec2(36., 15.) * self.scale,
            );
            self.panel(rect, GLASS, BRASS);
            self.paint
                .galley(rect.center() - text.size() * 0.5, text, GOLD);
        }
        action
    }
}

// Key names can grow from one glyph to e.g. "Home". Keep the panel layout
// fixed and reduce only unusually long lines.
pub(super) fn fit_size(text: &str, size: f32, width: f32) -> f32 {
    let units = text
        .chars()
        .map(|c| match c {
            ' ' => 0.32,
            _ if c.is_ascii() => 0.67,
            _ => 1.,
        })
        .sum::<f32>();
    size.min(width / units)
}

impl<'a> Board<'a> {
    pub fn new(
        ui: &'a mut egui::Ui,
        rect: Rect,
        lib: &'a ResourceLibrary,
        icons: &'a mut Icons,
    ) -> Self {
        Self {
            paint: ui.painter().with_clip_rect(rect),
            ui,
            rect,
            scale: rect.width() / PREVIEW_WIDTH as f32,
            lib,
            icons,
        }
    }
    pub fn at(&self, x: f32, y: f32) -> Pos2 {
        self.rect.min + vec2(x, y) * self.scale
    }
    pub fn area(&self, x: f32, y: f32, width: f32, height: f32) -> Rect {
        Rect::from_min_size(self.at(x, y), vec2(width, height) * self.scale)
    }
    pub fn font(&self, size: f32) -> FontId {
        FontId::proportional((size * self.scale).max(6.))
    }
    pub fn text(&self, x: f32, y: f32, size: f32, color: Color, text: impl ToString) {
        self.paint.text(
            self.at(x, y),
            Align2::LEFT_CENTER,
            text,
            self.font(size),
            color,
        );
    }
    pub fn center(&self, rect: Rect, size: f32, color: Color, text: impl ToString) {
        self.paint.text(
            rect.center(),
            Align2::CENTER_CENTER,
            text,
            self.font(size),
            color,
        );
    }
    pub fn panel(&self, rect: Rect, fill: Color, border: Color) {
        self.paint
            .rect(rect, 4., fill, Stroke::new(1., border), StrokeKind::Inside);
    }
    pub fn button(
        &self,
        id: impl std::hash::Hash + std::fmt::Debug,
        rect: Rect,
        label: &str,
        active: bool,
    ) -> bool {
        let response = self
            .ui
            .interact(rect, self.ui.make_persistent_id(id), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        let hover = response.hovered();
        let (bg, edge, text) = if active {
            (Color::from_rgb(96, 67, 34), GOLD, GOLD)
        } else if hover {
            (Color::from_rgb(59, 59, 62), GOLD, PAPER)
        } else {
            (
                Color::from_rgb(34, 39, 49),
                Color::from_rgb(77, 80, 87),
                PAPER,
            )
        };
        self.panel(rect, bg, edge);
        self.center(rect, 20., text, label);
        response.clicked()
    }
    pub fn icon(&mut self, rect: Rect, key: SkillKey) {
        self.draw_icon(rect, key, IconTone::Normal);
    }

    fn draw_icon(&mut self, rect: Rect, key: SkillKey, tone: IconTone) {
        let skill = six_profession_catalog().find(key).unwrap();
        let texture = if tone == IconTone::Normal {
            self.icons.get(self.ui.ctx(), self.lib, skill)
        } else {
            self.icons
                .texture(self.ui.ctx(), self.lib, &skill.icon.0, skill.icon.1, tone)
        };
        if let Some(texture) = texture {
            self.paint.image(
                texture,
                rect,
                Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                Color::WHITE,
            );
        } else {
            // A damaged or incomplete profession pack should still be usable.
            let bg = if skill.kind == SkillKind::Passive {
                Color::from_rgb(45, 62, 83)
            } else {
                Color::from_rgb(49, 74, 77)
            };
            self.paint.rect_filled(rect, 2., bg);
            let c = rect.center();
            let r = rect.width() * 0.46;
            self.paint.add(egui::Shape::convex_polygon(
                vec![
                    c + vec2(0., -r),
                    c + vec2(r, 0.),
                    c + vec2(0., r),
                    c + vec2(-r, 0.),
                ],
                Color::from_black_alpha(70),
                Stroke::new(1., BRASS),
            ));
            let label = skill.name.chars().next().unwrap_or('?');
            self.paint.text(
                c,
                Align2::CENTER_CENTER,
                label,
                FontId::proportional(rect.width() * 0.47),
                GOLD,
            );
        }
    }

    pub fn slot_rect(&self, index: usize) -> Rect {
        self.area(
            643. + 60. * (index % 7) as f32,
            823. + 60. * (index / 7) as f32,
            54.,
            54.,
        )
    }
    pub fn slots(&mut self, game: &mut Practice, bar: &Bar, edit: bool) -> Option<Edit> {
        let mut result = None;
        self.panel(
            self.area(631., 811., 438., 138.),
            Color::from_rgb(18, 18, 22),
            BRASS,
        );
        for (i, &binding) in bar.slots.iter().enumerate() {
            let rect = self.slot_rect(i);
            let label = game.keys.slot_label(i);
            let wide = label.chars().count() > 1;
            let response = self.ui.interact(
                rect,
                self.ui.make_persistent_id(("slot", i)),
                if edit && binding.is_some() {
                    Sense::click_and_drag()
                } else {
                    Sense::click()
                },
            );
            let hover = response.hovered();
            let drop = edit && response.dnd_hover_payload::<Drag>().is_some();
            let active = binding.is_some_and(|b| {
                game.session
                    .world()
                    .active()
                    .is_some_and(|t| t.request().key == b.key)
            });
            let selected = binding.is_some_and(|b| game.selected().key() == b.key);
            let border = if drop {
                SKY
            } else if active || hover {
                GOLD
            } else if selected {
                BRASS
            } else {
                Color::from_rgb(80, 78, 80)
            };
            if hover {
                self.ui.ctx().set_cursor_icon(if edit {
                    egui::CursorIcon::Grab
                } else {
                    egui::CursorIcon::PointingHand
                });
            }
            if edit {
                if let Some(b) = binding {
                    response.dnd_set_drag_payload(Drag {
                        binding: b,
                        slot: Some(i),
                    });
                }
                if let Some(payload) = response.dnd_release_payload::<Drag>() {
                    result = Some(Edit::Drop(*payload, i));
                } else if response.secondary_clicked() {
                    result = Some(Edit::Clear(i));
                } else if response.clicked() {
                    result = Some(Edit::Pick(i));
                }
            } else if response.contains_pointer() && self.ui.input(|s| s.pointer.primary_pressed())
            {
                if let Err(e) = game.press(bar, i, Trigger::Mouse) {
                    game.notify(&e.to_string());
                }
                if !self.ui.input(|s| s.pointer.primary_down()) {
                    game.lift(Trigger::Mouse);
                }
            }
            self.panel(rect, Color::from_rgb(9, 12, 18), border);
            if let Some(b) = binding {
                let world = game.session.world();
                let icon = rect.shrink(2.);
                let tone = infighter_icons::shortcut_tone(world, b.key, edit);
                self.draw_icon(icon, b.key, tone);
                let cd = world.cooldown(b.key.id);
                let finish = hellbenter_seconds(world, b.key);
                if !edit && let Some(seconds) = finish {
                    let label = Rect::from_min_size(rect.min, vec2(54., 19.) * self.scale);
                    self.paint.rect_filled(label, 2., GOLD);
                    self.center(label, 16., INK, "终结");
                    let timer = if wide {
                        Rect::from_center_size(rect.center(), vec2(54., 17.) * self.scale)
                    } else {
                        Rect::from_min_size(
                            rect.left_bottom() - vec2(0., 21.) * self.scale,
                            vec2(33., 21.) * self.scale,
                        )
                    };
                    self.paint.rect_filled(timer, 2., GLASS);
                    self.center(timer, 15., GOLD, format!("{seconds}s"));
                } else if !edit && cd > 0. {
                    self.paint
                        .rect_filled(rect.shrink(1.), 2., Color::from_black_alpha(175));
                    self.center(
                        rect.translate(vec2(0., -3. * self.scale)),
                        23.,
                        Color::WHITE,
                        cooldown(cd),
                    );
                }
                if infighter_icons::fist(b.key)
                    && let Some(texture) = self.icons.texture(
                        self.ui.ctx(),
                        self.lib,
                        &b.skill().icon.0,
                        57,
                        IconTone::Normal,
                    )
                {
                    self.paint.image(
                        texture,
                        icon,
                        Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                        Color::WHITE,
                    );
                }
                if active || drop || hover {
                    self.paint.rect_stroke(
                        rect.expand(1.),
                        3.,
                        Stroke::new(2., border),
                        StrokeKind::Inside,
                    );
                }
                if hover {
                    let s = b.skill();
                    response.on_hover_ui_at_pointer(|ui| {
                        ui.set_max_width(300.);
                        ui.colored_label(GOLD, format!("{label}    {}    Lv.{}", s.name, s.level));
                        ui.colored_label(SKY, &s.controls().tags[b.variant as usize]);
                        if let Some(command) = command(s, &game.keys) {
                            ui.colored_label(SKY, command);
                        }
                        ui.label(note(s, b.variant, bar, &game.keys));
                        if let Some(link) = link(s, &game.keys) {
                            ui.colored_label(GOLD, link);
                        }
                        if let Some(seconds) = finish {
                            ui.colored_label(GOLD, format!("可再次按键终结，剩余 {seconds} 秒"));
                        } else if cd > 0. {
                            ui.label(format!("冷却剩余 {:.1} 秒", cd / 1000.));
                        }
                    });
                }
            } else {
                self.center(rect, 26., Color::from_gray(86), "+");
                if hover && label != key_cap(label) {
                    response.on_hover_text(label);
                }
            }
            let cap_size = if wide { vec2(44., 18.) } else { vec2(21., 21.) };
            let cap = Rect::from_min_max(rect.max - cap_size * self.scale, rect.max);
            self.paint
                .rect_filled(cap, 2., Color::from_black_alpha(222));
            self.center(
                cap,
                if wide { 15. } else { 18. },
                if hover || active { GOLD } else { PAPER },
                key_cap(label),
            );
        }
        result
    }
}
