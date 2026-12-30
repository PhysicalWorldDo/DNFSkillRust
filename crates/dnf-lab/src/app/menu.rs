//! Skill-book browsing and editing never send a cast to the live session.
use super::{
    hud::{self, BRASS, Board, Drag, Edit, GOLD, INK, MUTED, PAPER, SKY},
    practice::Practice,
    shortcuts::{Bar, Binding, Shortcuts},
    *,
};
use dnf_core::ProfessionKey;
use egui::{Align2, Color32 as Color, Rect, Sense, vec2};

mod chain;
mod professions;
#[cfg(test)]
mod tests;

fn requirement(s: &SkillRecord) -> String {
    if s.manifest["required_unknown"] == true {
        "需求未知".into()
    } else {
        format!("需{}级", s.required)
    }
}

fn trial_reason(manifest: &serde_json::Value) -> Option<&'static str> {
    Some(match manifest["trial_state"].as_str()? {
        "no-action" => "当前预设下，本次输入未见本体施放或代放。",
        "needs-longer-window" => "本次记录未覆盖完整收招。",
        "incomplete-device" => "已观察到装置，尚未录到退场。",
        "invisible-device" => "已记录装置判定，未见装置动画。",
        "incomplete-record" => "本次采样不完整，仍需复核。",
        "only-idle" => "本次只观察到待机动画。",
        _ => return None,
    })
}

fn observation_labels(
    observation: &serde_json::Value,
    variant: u32,
) -> (Option<&'static str>, Vec<&'static str>) {
    let empty = &observation["empty"];
    let scope = match (
        empty.is_object()
            && empty["options"]["variant"]
                .as_u64()
                .is_none_or(|v| v == u64::from(variant)),
        observation["device"].is_object(),
    ) {
        (true, true) => Some("本体待机，物件施放  ·  另有独立空场实测"),
        (true, false) => Some("另有独立空场实测"),
        (false, true) => Some("本体待机，物件施放"),
        _ => None,
    };
    let mut pending = Vec::new();
    if let Some(codes) = observation["gaps"].as_array() {
        for (code, label) in [
            ("attack", "部分判定"),
            ("visual", "部分特效"),
            ("lifetime", "持续时间"),
            ("summon", "召唤物外观"),
            ("target", "目标归属"),
        ] {
            if codes.iter().any(|v| v == code) {
                pending.push(label);
            }
        }
    }
    (scope, pending)
}

fn operation_notes(
    b: &Board<'_>,
    note: String,
    variants: usize,
    link: Option<String>,
    observation: &serde_json::Value,
    variant: u32,
) {
    let (scope, pending) = observation_labels(observation, variant);
    let heading = if variants <= 2 && (scope.is_some() || !pending.is_empty()) {
        385.
    } else {
        421.
    };
    b.text(1159., heading, 20., GOLD, "操作说明");
    if let Some(link) = link {
        b.paint.text(
            b.at(1548., heading),
            Align2::RIGHT_CENTER,
            link,
            b.font(18.),
            PAPER,
        );
    }
    let text = b.paint.layout(note, b.font(19.), PAPER, 389. * b.scale);
    let mut y = heading + 49. + text.size().y / b.scale;
    b.paint.galley(b.at(1159., heading + 27.), text, PAPER);
    if let Some(label) = scope {
        b.text(1159., y, 17., SKY, label);
        y += 27.;
    }
    for (i, items) in pending.chunks(3).enumerate() {
        if i == 0 {
            b.text(1159., y, 17., GOLD, "待核");
        }
        b.text(1212., y, 17., MUTED, items.join("、"));
        y += 24.;
    }
}

fn skill_title(
    b: &Board<'_>,
    pos: egui::Pos2,
    s: &SkillRecord,
    width: f32,
    size: f32,
    color: Color,
) {
    // Some 115us display names are full English phrases. Keep the font
    // legible and elide overflow instead of shrinking to a few pixels.
    let units = s
        .name
        .chars()
        .map(|c| if c.is_ascii() { 0.56 } else { 1. })
        .sum::<f32>();
    let font = b.font((width / units.max(1.)).clamp(16., size));
    let mut job = egui::text::LayoutJob::simple(s.name.clone(), font, color, width * b.scale);
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    let text = b.paint.layout_job(job);
    b.paint
        .galley(pos - vec2(0., text.size().y * 0.5), text, color);
}

pub(super) struct Book {
    selected: Binding,
    kind: CatalogKindFilter,
    picker: Option<professions::Picker>,
    playable_only: bool,
    message: String,
    confirming_reset: bool,
    placing: bool,
    arranging: bool,
    candidate: Option<SkillKey>,
}

#[derive(Default)]
pub(super) struct Change {
    save: bool,
    close: bool,
    enter: bool,
    edit_keys: bool,
}

impl Book {
    pub(super) fn notify_keys_saved(&mut self) {
        self.message = "键位已保存".into();
    }

    pub fn new(selected: Binding) -> Self {
        Self {
            selected,
            kind: if selected.skill().kind == SkillKind::Active {
                CatalogKindFilter::Active
            } else {
                CatalogKindFilter::Passive
            },
            picker: None,
            playable_only: false,
            message: String::new(),
            confirming_reset: false,
            placing: false,
            arranging: false,
            candidate: None,
        }
    }

    fn show(
        &mut self,
        board: &mut Board<'_>,
        game: &mut Practice,
        sets: &mut Shortcuts,
        warning: Option<&str>,
    ) -> Change {
        let mut change = Change::default();
        board
            .paint
            .rect_filled(board.rect, 0., Color::from_black_alpha(162));
        if self.picker.is_some() {
            return self.show_picker(board, game, sets);
        }
        board.panel(board.area(96., 30., 1508., 753.), INK, BRASS);
        board.text(132., 79., 32., GOLD, "技能页");
        let catalog = six_profession_catalog();
        let job = self.selected.key.profession();
        let p = catalog.profession(job.job, job.branch).unwrap();
        if board.button(
            "choose-job",
            board.area(282., 53., 196., 50.),
            "切换职业",
            false,
        ) {
            self.picker = Some(professions::Picker::new(game));
            self.placing = false;
            self.confirming_reset = false;
            egui::DragAndDrop::clear_payload(board.ui.ctx());
            return change;
        }
        board.text(
            507.,
            78.,
            23.,
            GOLD,
            format!(
                "{}   ·   {}   {}:{}",
                professions::family(p.job),
                p.name,
                p.job,
                p.branch
            ),
        );
        let current = game.selected().key().profession();
        let browsing = current != job;
        if browsing {
            board.text(1080., 78., 19., MUTED, "仅浏览   ·   试炼职业未切换");
        } else if board.button(
            "edit-keys",
            board.area(1258., 53., 147., 50.),
            "F2  键位",
            false,
        ) {
            change.edit_keys = true;
            return change;
        }
        change.close = board.button(
            "close-book",
            board.area(1425., 53., 147., 50.),
            "关闭  Esc",
            false,
        );
        let bar = sets.bar_mut(job);
        self.filters(board, p);
        let mut skills: Vec<_> = p
            .skills
            .iter()
            .filter(|s| {
                self.kind.accepts(s.kind)
                    && (!self.playable_only
                        || game.supports(Binding::default_for(s))
                        || !browsing && shortcuts::manual_command(s).is_some())
                    && (!self.arranging || dnf_skills::chain::allowed(job, s.skill))
            })
            .collect();
        skills.sort_by_key(|s| (s.required, s.skill));
        board.paint.text(
            board.at(1112., 149.),
            Align2::RIGHT_CENTER,
            format!("共 {} 项    ·    按需求等级排列", skills.len()),
            board.font(19.),
            MUTED,
        );
        if !self.arranging
            && !skills.iter().any(|s| s.key() == self.selected.key)
            && let Some(s) = skills.first()
        {
            self.pick(s, bar);
        }
        self.grid(board, &skills, bar, game);
        if skills.is_empty() && !self.arranging {
            board.center(
                board.area(1135., 182., 428., 520.),
                21.,
                MUTED,
                "可切换分类或关闭「仅可试炼」",
            );
        } else {
            self.details(board, bar, game, &mut change);
        }
        if browsing {
            let playing = catalog.profession(current.job, current.branch).unwrap();
            if board.ui.input(|i| i.key_pressed(egui::Key::F3)) {
                self.message = "当前职业仅供查阅，无法播放演示。".into();
            }
            board.panel(board.area(96., 814., 1508., 130.), INK, BRASS);
            board.text(
                132.,
                878.,
                22.,
                PAPER,
                format!(
                    "正在浏览{}的技能。关闭技能页后继续{}的试炼。",
                    p.name, playing.name
                ),
            );
            if board.button(
                "back-to-practice",
                board.area(1127., 850., 212., 57.),
                "返回试炼职业",
                false,
            ) {
                *self = Self::new(Binding {
                    key: game.selected().key(),
                    variant: game.variant(),
                });
            }
            change.close |=
                board.button("done", board.area(1358., 850., 214., 57.), "完成   K", true);
            if !self.message.is_empty() {
                board.text(132., 747., 20., GOLD, &self.message);
            }
            return change;
        }
        if let Some(edit) = board.slots(game, bar, true) {
            self.confirming_reset = false;
            match edit {
                Edit::Drop(drag, to) => {
                    let changed = if let Some(from) = drag.slot {
                        bar.swap(from, to)
                    } else {
                        bar.bind(to, drag.binding)
                    };
                    if changed {
                        self.equipped(bar, to, &game.keys);
                        change.save = true;
                    }
                }
                Edit::Clear(i) => {
                    if bar.clear(i) {
                        self.message = format!("已清空  {}", game.keys.slot_label(i));
                        change.save = true;
                    }
                }
                Edit::Pick(i) => {
                    if let Some(binding) = bar.slots[i]
                        && !self.placing
                    {
                        self.focus(binding);
                    } else if (!skills.is_empty() || self.arranging)
                        && self.selected.valid_for(job)
                        && game.supports(self.selected)
                    {
                        change.save |= bar.bind(i, self.selected);
                        self.equipped(bar, i, &game.keys);
                    }
                }
            }
        }
        let dragging = egui::DragAndDrop::payload::<Drag>(board.ui.ctx());
        if dragging.is_none()
            && (!skills.is_empty() || self.arranging)
            && !board.ui.ctx().egui_wants_keyboard_input()
            && let Some(index) = board.ui.input(|i| {
                i.events.iter().find_map(|e| {
                    let egui::Event::Key {
                        key,
                        physical_key,
                        pressed: true,
                        repeat: false,
                        modifiers,
                        ..
                    } = *e
                    else {
                        return None;
                    };
                    let key = keybind::event_key(key, physical_key);
                    if keybind::allows_press(key, modifiers) {
                        game.keys.slot_for(key)
                    } else {
                        None
                    }
                })
            })
            && game.supports(self.selected)
            && bar.bind(index, self.selected)
        {
            self.equipped(bar, index, &game.keys);
            change.save = true;
        }
        let linked = self.selected.skill().is_linked_active().then(|| {
            format!(
                "此技能不能单独施放或配栏。进入手动演练后按 {}，按 F3 重播演示。",
                game.keys.label(egui::Key::V)
            )
        });
        let msg = warning.unwrap_or_else(|| {
            if self.placing {
                "请点击下方任意技能格，替换其中的技能。已有的技能会交换位置。"
            } else if !self.message.is_empty() {
                &self.message
            } else if self.arranging {
                "将左侧技能拖到右侧编号格。选择技能格即可把整套连招装入技能栏。"
            } else if shortcuts::manual_command(self.selected.skill()).is_some() {
                "返回试炼后可直接输入指令，无需配栏。"
            } else if !game.supports(self.selected) {
                "此技能仅供查阅，暂不支持试炼和配栏。"
            } else if let Some(linked) = linked.as_deref() {
                linked
            } else if hud::command(self.selected.skill(), &game.keys).is_some() {
                "返回试炼后可直接输入指令，无需配栏。也可拖到技能栏或按快捷键装入。"
            } else {
                "拖动主动技能到下方技能栏，或选中技能后按对应快捷键。"
            }
        });
        board.text(
            132.,
            747.,
            20.,
            if warning.is_some() || self.placing || !self.message.is_empty() {
                GOLD
            } else {
                MUTED
            },
            msg,
        );
        board.text(921., 747., 18., MUTED, "滚轮浏览更多技能");
        board.panel(board.area(96., 814., 506., 130.), INK, BRASS);
        board.text(126., 852., 23., GOLD, format!("{}   ·   技能栏", p.name));
        board.text(
            126.,
            903.,
            19.,
            PAPER,
            "拖动换位      右键清空      点击空位装入",
        );
        board.panel(board.area(1098., 814., 506., 130.), INK, BRASS);
        let reset = if self.confirming_reset {
            "确认重置本职业"
        } else {
            "恢复默认配栏"
        };
        if board.button(
            "reset-bar",
            board.area(1127., 850., 212., 57.),
            reset,
            false,
        ) {
            if self.confirming_reset {
                *bar = Bar::preset(job);
                if let Some(primary) = bar.primary() {
                    self.focus(primary);
                }
                self.message = "已恢复本职业的默认技能栏".into();
                change.save = true;
            } else {
                self.confirming_reset = true;
                self.placing = false;
            }
        }
        change.close |= board.button("done", board.area(1358., 850., 214., 57.), "完成   K", true);
        if let Some(drag) = dragging
            && let Some(pos) = board.ui.ctx().pointer_hover_pos()
        {
            let icon = Rect::from_min_size(
                pos + vec2(14., 14.) * board.scale,
                vec2(52., 52.) * board.scale,
            );
            board.panel(icon.expand(3. * board.scale), INK, GOLD);
            board.icon(icon, drag.binding.key);
            board.ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        }
        if change.save || change.enter {
            sets.last = job;
            change.save = true;
        }
        change
    }

    fn focus(&mut self, binding: Binding) {
        self.arranging = false;
        self.candidate = None;
        self.selected = binding;
        self.kind = CatalogKindFilter::Active;
        self.message.clear();
        self.confirming_reset = false;
        self.placing = false;
    }

    fn equipped(&mut self, bar: &Bar, index: usize, keys: &keybind::Keymap) {
        let binding = bar.slots[index].expect("just bound");
        if binding != self.selected {
            self.focus(binding);
        }
        self.message = format!(
            "已装入  {}    {}",
            keys.slot_label(index),
            binding.skill().name
        );
        self.confirming_reset = false;
        self.placing = false;
    }

    fn details(
        &mut self,
        b: &mut Board<'_>,
        bar: &mut Bar,
        game: &mut Practice,
        change: &mut Change,
    ) {
        let s = self.selected.skill();
        let active = shortcuts::standalone(s);
        let controls = s.controls();
        let index = bar.index(s.key());
        b.panel(
            b.area(1135., 126., 437., 581.),
            Color::from_rgb(27, 31, 40),
            Color::from_rgb(65, 68, 79),
        );
        let icon = b.area(1158., 150., 72., 72.);
        b.icon(icon, s.key());
        skill_title(b, b.at(1250., 168.), s, 295., 25., GOLD);
        b.text(
            1250.,
            205.,
            18.,
            MUTED,
            format!(
                "{}   技能等级 {}   编号 {}",
                s.kind.label_zh(),
                s.learned_level()
                    .map_or_else(|| "未知".into(), |level| level.to_string()),
                s.skill
            ),
        );
        b.ui.interact(
            b.area(1158., 150., 390., 72.),
            b.ui.make_persistent_id("skill-info"),
            Sense::hover(),
        )
        .on_hover_ui_at_pointer(|ui| {
            ui.set_max_width(460.);
            catalog_details(ui, s);
        });
        let playable =
            game.supports(self.selected) && bar.profession == game.selected().key().profession();
        if let Some(command) = hud::command(s, &game.keys) {
            let font = b.font(hud::fit_size(&command, 20., 251.));
            b.paint.text(
                b.at(1548., 259.),
                Align2::RIGHT_CENTER,
                command,
                font,
                if playable { SKY } else { MUTED },
            );
        }
        if let Some((command, note)) = shortcuts::manual_command(s) {
            let command = hud::input_text(command, &game.keys);
            b.text(1159., 259., 20., SKY, format!("试炼指令   {command}"));
            let text = b
                .paint
                .layout(note.into(), b.font(19.), PAPER, 389. * b.scale);
            b.paint.galley(b.at(1159., 298.), text, PAPER);
            return;
        }
        if !playable {
            b.text(1159., 259., 20., GOLD, "仅供查阅");
            let reason = if let Some(detail) = trial_reason(&s.manifest) {
                detail
            } else if s.learned_level().is_none() {
                "当前试玩档没有对应预设，无法核实此技能的等级和施放条件。"
            } else if self.selected.playable() {
                "此职业试炼未能打开，请检查本机资源。"
            } else if s.level == 0 {
                "当前预设未学习此技能。"
            } else if s.is_linked_active() {
                "仅支持联动演练，关联主动技能或演练条件仍待核实。"
            } else if s.kind == SkillKind::Passive {
                "被动技能不能单独施放，目前没有对应的演练。"
            } else if s.manifest["route"] == "no-cast-route" {
                "当前预设没有对应的施放入口。"
            } else if s.action.is_none_or(|a| a < 0) {
                "没有可用的施放动作。"
            } else {
                "施放动作或演练条件仍待核实，暂不支持配栏和演示。"
            };
            let text = b
                .paint
                .layout(reason.into(), b.font(20.), PAPER, 389. * b.scale);
            b.paint.galley(b.at(1159., 298.), text, PAPER);
            b.text(
                1159.,
                425.,
                19.,
                MUTED,
                format!("技能键   {}      {}", s.key(), requirement(s)),
            );
            b.text(
                1159.,
                470.,
                18.,
                MUTED,
                "将鼠标悬停在技能名称上查看来源和参数",
            );
            return;
        }
        let demo = game.keys.label(egui::Key::V);
        let label = match index {
            Some(i) => format!("已装入  {}", game.keys.slot_label(i)),
            None if active => "未装入".into(),
            None if s.is_linked_active() => format!("联动演练  {demo}"),
            None if !s.is_legacy() => format!("关联演练  {demo}"),
            _ => format!("被动对照  {demo}"),
        };
        b.text(
            1159.,
            259.,
            hud::fit_size(&label, 19., 130.),
            if active { SKY } else { MUTED },
            label,
        );
        if s.skill == 452 && s.is_legacy() {
            self.chain_controls(b, bar, change, &game.keys);
        } else {
            for (i, name) in controls.tags.iter().enumerate() {
                let width = if controls.tags.len() == 1 { 389. } else { 190. };
                let area = b.area(
                    1159. + 199. * (i % 2) as f32,
                    291. + 52. * (i / 2) as f32,
                    width,
                    44.,
                );
                let variant = Binding {
                    key: s.key(),
                    variant: i as u32,
                };
                if !game.supports(variant) {
                    b.center(area, 18., MUTED, "此形态未开放");
                    continue;
                }
                if b.button(
                    ("variant", s.key(), i),
                    area,
                    name,
                    self.selected.variant == i as u32,
                ) {
                    self.selected = variant;
                    if let Some(index) = index
                        && bar.bind(index, self.selected)
                    {
                        change.save = true;
                        self.message = format!(
                            "已更新  {}    {}    {}",
                            game.keys.slot_label(index),
                            s.name,
                            name
                        );
                    }
                }
            }
            operation_notes(
                b,
                hud::note(s, self.selected.variant, bar, &game.keys),
                controls.tags.len(),
                hud::link(s, &game.keys),
                &s.manifest["observation"],
                self.selected.variant,
            );
        }
        let area = b.area(1159., 630., 190., 51.);
        let manual = if self.placing {
            "取消装入"
        } else if active {
            "选择技能格"
        } else {
            "手动演练"
        };
        if b.button("prepare", area, manual, self.placing) {
            if active {
                self.placing = !self.placing;
                self.confirming_reset = false;
            } else {
                match game.enter(s.key(), self.selected.variant, false) {
                    Ok(()) => {
                        change.enter = true;
                        change.close = true;
                    }
                    Err(e) => self.message = e.to_string(),
                }
            }
        }
        if b.button(
            "preview",
            b.area(1358., 630., 190., 51.),
            if s.skill == 452 && s.is_legacy() {
                "原版演示"
            } else {
                "播放演示"
            },
            true,
        ) {
            match game.enter(s.key(), self.selected.variant, true) {
                Ok(()) => {
                    change.enter = true;
                    change.close = true;
                }
                Err(e) => self.message = e.to_string(),
            }
        }
    }

    fn pick(&mut self, s: &SkillRecord, bar: &Bar) {
        self.arranging = false;
        self.candidate = None;
        self.selected = bar
            .index(s.key())
            .and_then(|i| bar.slots[i])
            .unwrap_or_else(|| Binding::default_for(s));
        self.message.clear();
        self.placing = false;
        self.confirming_reset = false;
    }

    fn filters(&mut self, b: &mut Board<'_>, p: &dnf_skills::ProfessionCatalog) {
        if self.arranging {
            b.text(130., 149., 22., GOLD, "可加入连招的技能");
        } else {
            for (i, kind) in [
                CatalogKindFilter::Active,
                CatalogKindFilter::Passive,
                CatalogKindFilter::All,
            ]
            .into_iter()
            .enumerate()
            {
                let count = p.skills.iter().filter(|s| kind.accepts(s.kind)).count();
                let title = format!("{}  {count}", kind.label());
                if b.button(
                    ("kind", i),
                    b.area(128. + 161. * i as f32, 127., 151., 43.),
                    &title,
                    self.kind == kind,
                ) {
                    self.kind = kind;
                    self.message.clear();
                    self.placing = false;
                }
            }
            if b.button(
                "playable-only",
                b.area(611., 127., 151., 43.),
                "仅可试炼",
                self.playable_only,
            ) {
                self.playable_only = !self.playable_only;
                self.placing = false;
                self.message.clear();
            }
        }
    }

    fn grid(
        &mut self,
        b: &mut Board<'_>,
        skills: &[&'static SkillRecord],
        bar: &Bar,
        game: &Practice,
    ) {
        let rect = b.area(128., 191., 993., 516.);
        if skills.is_empty() {
            b.center(rect, 24., MUTED, "没有符合条件的技能");
            return;
        }
        let mut area = b.ui.new_child(
            egui::UiBuilder::new()
                .id_salt("skills-grid")
                .layout(egui::Layout::top_down(egui::Align::Min))
                .max_rect(rect),
        );
        area.set_clip_rect(rect);
        area.spacing_mut().item_spacing = vec2(0., 0.);
        let scale = b.scale;
        area.spacing_mut().scroll = egui::style::ScrollStyle::solid();
        area.spacing_mut().scroll.bar_width = (9. * scale).max(6.);
        egui::ScrollArea::vertical()
            .id_salt((
                "skills",
                bar.profession,
                self.kind.label(),
                self.arranging,
                self.playable_only,
            ))
            .auto_shrink([false, false])
            .max_height(rect.height())
            .show(&mut area, |ui| {
                let (items, _) = ui.allocate_exact_size(
                    vec2(
                        ui.available_width(),
                        skills.len().div_ceil(4) as f32 * 74. * scale,
                    ),
                    Sense::hover(),
                );
                let step = items.width() / 4.;
                let paint = b.paint.clone();
                b.paint = ui.painter().with_clip_rect(rect);
                for (i, &s) in skills.iter().enumerate() {
                    let min = items.min + vec2(step * (i % 4) as f32, 74. * scale * (i / 4) as f32);
                    let card = Rect::from_min_size(min, vec2(step - 8. * scale, 66. * scale));
                    if !card.intersects(rect) {
                        continue;
                    }
                    let playable = game.supports(Binding::default_for(s));
                    let active = playable && shortcuts::standalone(s);
                    let key = s.key();
                    let response = ui.interact(
                        card,
                        ui.make_persistent_id(("card", key)),
                        if active {
                            Sense::click_and_drag()
                        } else {
                            Sense::click()
                        },
                    );
                    if self.arranging && response.clicked() {
                        self.candidate = Some(key);
                        self.message = format!("已选择 {}，点击右侧编号格放入连招", s.name);
                    } else if !self.arranging
                        && (response.clicked()
                            || (response.drag_started()
                                && !(self.selected.key.id == 452
                                    && self.selected.skill().is_legacy())))
                        && self.selected.key != key
                    {
                        self.pick(s, bar);
                    }
                    if active {
                        response.dnd_set_drag_payload(Drag {
                            binding: if key == self.selected.key {
                                self.selected
                            } else {
                                bar.index(key)
                                    .and_then(|i| bar.slots[i])
                                    .unwrap_or_else(|| Binding::default_for(s))
                            },
                            slot: None,
                        });
                    }
                    let selected = key == self.selected.key || self.candidate == Some(key);
                    let hover = response.hovered();
                    let index = bar.index(key);
                    let (color, edge) = if selected {
                        (Color::from_rgb(71, 55, 37), GOLD)
                    } else if hover {
                        (Color::from_rgb(48, 55, 67), SKY)
                    } else {
                        (Color::from_rgb(31, 36, 46), Color::from_rgb(54, 60, 71))
                    };
                    b.panel(card, color, edge);
                    let origin = |x, y| card.min + vec2(x, y) * scale;
                    let icon = Rect::from_min_size(origin(10., 10.), vec2(46., 46.) * scale);
                    b.icon(icon, key);
                    skill_title(
                        b,
                        origin(66., 21.),
                        s,
                        156.,
                        19.,
                        if selected { GOLD } else { PAPER },
                    );
                    b.paint.text(
                        origin(66., 46.),
                        Align2::LEFT_CENTER,
                        format!(
                            "{}  {}{}",
                            s.kind.label_zh(),
                            requirement(s),
                            if shortcuts::manual_command(s).is_some() {
                                "  指令"
                            } else if !playable {
                                "  查阅"
                            } else if s.is_linked_active() {
                                "  联动"
                            } else {
                                ""
                            }
                        ),
                        b.font(16.),
                        if playable && !active { SKY } else { MUTED },
                    );
                    if let Some(index) = index {
                        let label = hud::key_cap(game.keys.slot_label(index));
                        let wide = label.chars().count() > 1;
                        let width = if wide { 45. } else { 29. };
                        let cap = Rect::from_min_size(
                            origin(223. - width, 34.),
                            vec2(width, 24.) * scale,
                        );
                        b.panel(cap, Color::from_rgb(26, 24, 22), BRASS);
                        b.center(cap, if wide { 15. } else { 17. }, GOLD, label);
                    }
                    if hover {
                        response.on_hover_ui(|ui| {
                            ui.label(format!("{}   {}", s.key(), s.name));
                            if let Some(index) = index {
                                ui.colored_label(
                                    GOLD,
                                    format!("已装入  {}", game.keys.slot_label(index)),
                                );
                            }
                            if let Some(command) = hud::command(s, &game.keys) {
                                ui.colored_label(if playable { SKY } else { MUTED }, command);
                            }
                        });
                        ui.ctx().set_cursor_icon(if active {
                            egui::CursorIcon::Grab
                        } else {
                            egui::CursorIcon::PointingHand
                        });
                    }
                }
                b.paint = paint;
            });
    }
}

impl LabApp {
    pub(super) fn open_book(&mut self) {
        self.practice.release();
        let key = self.practice.selected().key();
        let bar = self.shortcuts.bar(key.profession());
        self.book = Book::new(
            bar.index(key)
                .and_then(|i| bar.slots[i])
                .unwrap_or(Binding {
                    key,
                    variant: self.practice.variant(),
                }),
        );
        self.show_catalog = true;
    }
    pub(super) fn close_book(&mut self, ctx: &egui::Context) {
        self.show_catalog = false;
        let picked = self.book.selected;
        let bar = self.shortcuts.bar(picked.key.profession());
        if !self.practice.guided
            && picked.key.profession() == self.practice.selected().key().profession()
            && picked.valid_for(bar.profession)
            && self.practice.supports(picked)
            && self.practice.session.world().active().is_none()
            && shortcuts::standalone(self.practice.selected())
            && (bar.index(picked.key).is_some() || picked.skill().command().is_some())
        {
            self.practice.session.select(picked.key, picked.variant);
            self.practice.dirty = true;
        }
        egui::DragAndDrop::clear_payload(ctx);
        ctx.memory_mut(|m| {
            if let Some(id) = m.focused() {
                m.surrender_focus(id)
            }
        });
        self.practice.last_wall = Instant::now();
    }
    pub(super) fn skill_page(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let mut board = Board::new(ui, rect, &self.resources, &mut self.icons);
        let change = self.book.show(
            &mut board,
            &mut self.practice,
            &mut self.shortcuts,
            self.layout_warning.as_deref(),
        );
        if change.edit_keys {
            self.open_keys(ui.ctx());
            return;
        }
        if change.save
            && let Some(path) = &self.layout_path
        {
            self.layout_warning = self
                .shortcuts
                .save(path)
                .err()
                .map(|e| format!("配栏仅本次有效，保存失败  {e}"));
        }
        if change.enter {
            self.view_mode = ViewMode::Practice;
            self.playing = false;
            self.trial_playing = false;
            self.refresh_session();
        }
        if change.close {
            self.close_book(ui.ctx());
        }
    }
}
