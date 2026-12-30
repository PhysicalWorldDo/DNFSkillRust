use super::{BASIC, KEYS, Key, Keymap, MODIFIERS, event_key};
use crate::app::{
    LabApp, egui,
    hud::{BRASS, Board, GOLD, INK, MUTED, PAPER, SKY},
    shortcuts::Bar,
    six_profession_catalog,
};
use egui::{Color32 as Color, Event, Rect, Sense, vec2};

pub(in crate::app) struct Editor {
    draft: Keymap,
    listening: Option<Key>,
    message: String,
}

enum Action {
    Cancel,
    Save,
}

fn name(key: Key) -> String {
    if let Some((_, name)) = BASIC.iter().find(|(k, _)| *k == key) {
        return (*name).into();
    }
    let i = KEYS.iter().position(|&k| k == key).unwrap();
    format!(
        "技能栏{}排第 {} 格",
        if i < 7 { "上" } else { "下" },
        i % 7 + 1
    )
}

impl Editor {
    fn input(&mut self, input: &egui::InputState) -> Option<Action> {
        if !input.focused {
            if self.listening.take().is_some() {
                self.message = "窗口失去焦点，已取消录入".into();
            }
            return None;
        }
        for event in &input.events {
            let Event::Key {
                key,
                physical_key,
                pressed: true,
                repeat: false,
                modifiers,
                ..
            } = *event
            else {
                continue;
            };
            if key == Key::Escape {
                if self.listening.take().is_none() {
                    return Some(Action::Cancel);
                }
                self.message.clear();
                return None;
            }
            // Ignore stray presses while idle, but still process a later Esc
            // when several keyboard transitions arrived between redraws.
            let Some(logical) = self.listening else {
                continue;
            };
            let key = event_key(key, physical_key);
            let other = self.draft.logical(key);
            if (!modifiers.is_none() && !MODIFIERS.contains(&key)) || !self.draft.bind(logical, key)
            {
                self.message = "保留键或组合键无法录入，请按其他单键，或按 Esc 取消录入".into();
                return None;
            }
            self.listening = None;
            self.message = format!("{}  已设为 {}", name(logical), self.draft.label(logical));
            if let Some(old) = other.filter(|&old| old != logical) {
                self.message.push_str(&format!(
                    "    ·    已交换，{}  改为 {}",
                    name(old),
                    self.draft.label(old)
                ));
            }
            break;
        }
        None
    }

    fn cell(&mut self, b: &Board<'_>, rect: Rect, logical: Key, current: &Keymap) {
        let response =
            b.ui.interact(
                rect,
                b.ui.make_persistent_id(("key", logical)),
                Sense::click(),
            )
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        if response.clicked() {
            self.listening = Some(logical);
            self.message = format!("正在录入「{}」    按一个新键，Esc 取消录入", name(logical));
            b.ui.ctx().request_repaint();
        }
        let active = self.listening == Some(logical);
        let label = self.draft.label(logical);
        let changed = label != current.label(logical);
        let (fill, border) = if active {
            (Color::from_rgb(96, 67, 34), GOLD)
        } else if response.hovered() {
            (Color::from_rgb(50, 52, 60), GOLD)
        } else if changed {
            (Color::from_rgb(28, 49, 65), SKY)
        } else {
            (Color::from_rgb(34, 39, 49), Color::from_rgb(77, 80, 87))
        };
        b.panel(rect, fill, border);
        let top = Rect::from_min_size(rect.min, vec2(rect.width(), 55. * b.scale));
        let color = if active {
            GOLD
        } else if changed {
            SKY
        } else {
            PAPER
        };
        b.center(
            top,
            if active {
                22.
            } else if label.chars().count() > 4 {
                24.
            } else {
                30.
            },
            color,
            if active { "请按键" } else { label },
        );
    }

    fn show(&mut self, b: &mut Board<'_>, current: &Keymap, bar: &Bar) -> Option<Action> {
        // Space and Enter must never also activate an egui button while recording.
        let action = b.ui.input_mut(|i| {
            let action = self.input(i);
            i.events.retain(|e| !matches!(e, Event::Key { .. }));
            action
        });
        b.paint
            .rect_filled(b.rect, 0., Color::from_black_alpha(162));
        b.panel(b.area(154., 62., 1392., 832.), INK, BRASS);
        b.text(200., 119., 34., GOLD, "键位设置");
        b.text(
            390.,
            121.,
            21.,
            MUTED,
            "所有职业共用    ·    不改变各职业的技能栏和连招",
        );
        b.text(
            200.,
            176.,
            23.,
            PAPER,
            "点击下方按键，再按新键。若该键已被占用，两项会自动交换。",
        );
        b.text(1256., 176., 20., SKY, "蓝色标记为未保存的修改");
        b.text(200., 239., 23., GOLD, "移动");
        b.text(736., 239., 23., GOLD, "基础操作");
        for (i, (key, label)) in BASIC.into_iter().enumerate() {
            let x = 200. + i as f32 * 130. + if i >= 4 { 16. } else { 0. };
            self.cell(b, b.area(x, 265., 114., 96.), key, current);
            b.center(b.area(x, 318., 114., 32.), 20., MUTED, label);
        }
        let p = six_profession_catalog()
            .profession(bar.profession.job, bar.profession.branch)
            .unwrap();
        b.text(200., 409., 23., GOLD, "技能快捷键");
        b.text(
            350.,
            409.,
            20.,
            MUTED,
            format!("当前配栏    ·    {}", p.name),
        );
        for (i, key) in KEYS.into_iter().enumerate() {
            let x = 200. + (i % 7) as f32 * 188.;
            let y = 436. + (i / 7) as f32 * 125.;
            self.cell(b, b.area(x, y, 172., 109.), key, current);
            if let Some(skill) = bar.slots[i] {
                b.icon(b.area(x + 10., y + 58., 38., 38.), skill.key);
                let mut job = egui::text::LayoutJob::simple(
                    skill.skill().name.clone(),
                    b.font(18.),
                    PAPER,
                    108. * b.scale,
                );
                job.wrap.max_rows = 1;
                job.wrap.break_anywhere = true;
                let text = b.paint.layout_job(job);
                b.paint.galley(
                    b.at(x + 55., y + 77.) - vec2(0., text.size().y * 0.5),
                    text,
                    PAPER,
                );
            } else {
                b.center(b.area(x, y + 55., 172., 41.), 19., MUTED, "空技能格");
            }
        }
        if self.message.is_empty() {
            b.text(200., 726., 20., MUTED, "可单独使用左右 Shift、Ctrl、Alt，也可用字母、数字、方向键、空格、常用标点、编辑区按键和 F6–F12。");
        } else {
            b.text(200., 726., 22., GOLD, &self.message);
        }
        if b.button(
            "reset-keys",
            b.area(200., 792., 192., 55.),
            "恢复默认键位",
            false,
        ) {
            self.listening = None;
            self.draft = Keymap::default();
            self.message = "已选用默认键位，保存后生效".into();
            b.ui.ctx().request_repaint();
        }
        if b.button(
            "cancel-keys",
            b.area(1080., 792., 180., 55.),
            "取消  Esc",
            false,
        ) {
            return Some(Action::Cancel);
        }
        if b.button(
            "save-keys",
            b.area(1280., 792., 220., 55.),
            "保存并应用",
            true,
        ) {
            return Some(Action::Save);
        }
        action
    }
}

impl LabApp {
    pub(in crate::app) fn open_keys(&mut self, ctx: &egui::Context) {
        self.practice.release();
        egui::DragAndDrop::clear_payload(ctx);
        ctx.memory_mut(|m| {
            if let Some(id) = m.focused() {
                m.surrender_focus(id);
            }
        });
        self.key_editor = Some(Editor {
            draft: self.practice.keys,
            listening: None,
            message: String::new(),
        });
        ctx.request_repaint();
    }

    pub(in crate::app) fn edit_keys(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let editor = self.key_editor.as_mut().unwrap();
        let bar = self
            .shortcuts
            .bar(self.practice.selected().key().profession());
        let action = editor.show(
            &mut Board::new(ui, rect, &self.resources, &mut self.icons),
            &self.practice.keys,
            bar,
        );
        let Some(action) = action else { return };
        ui.ctx().request_repaint();
        if matches!(action, Action::Save) {
            if let Err(error) = editor.draft.save(&self.key_path) {
                editor.listening = None;
                editor.message = format!("保存失败，请检查程序目录是否可写。{error}");
                return;
            }
            self.practice.keys = editor.draft;
            if self.show_catalog {
                self.book.notify_keys_saved();
            } else {
                self.practice.notify("键位已保存");
            }
        }
        self.key_editor = None;
        self.practice.last_wall = std::time::Instant::now();
    }
}
