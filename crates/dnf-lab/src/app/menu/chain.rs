//! The combo is one normal shortcut. Its four numbered cells are an ordered
//! list of supported skills, independent of their positions on the bar.
use super::*;
use dnf_skills::chain::{allowed, default_chain};

impl Book {
    pub(super) fn chain_controls(
        &mut self,
        b: &mut Board<'_>,
        bar: &mut Bar,
        change: &mut Change,
        keys: &keybind::Keymap,
    ) {
        let job = bar.profession;
        let title = if self.arranging {
            "完成编排"
        } else {
            "编辑连招"
        };
        if b.button(
            "edit-chain",
            b.area(1159., 291., 190., 44.),
            title,
            self.arranging,
        ) {
            self.arranging = !self.arranging;
            self.candidate = None;
            self.kind = CatalogKindFilter::Active;
            self.message.clear();
            self.placing = false;
        }
        if b.button(
            "restore-chain",
            b.area(1358., 291., 190., 44.),
            "默认顺序",
            false,
        ) {
            let initial = default_chain(job);
            if bar.chain != initial {
                bar.chain = initial.to_vec();
                change.save = true;
            }
            self.message = "已恢复本职业的默认连招".into();
            self.candidate = None;
        }
        for n in 0..4 {
            let rect = b.area(1159. + 100. * n as f32, 358., 88., 88.);
            let member = bar.chain.get(n).copied();
            let response = b.ui.interact(
                rect,
                b.ui.make_persistent_id(("member", n)),
                if member.is_some() {
                    Sense::click_and_drag()
                } else {
                    Sense::click()
                },
            );
            let hover = response.hovered();
            let dragging = response.dnd_hover_payload::<Drag>();
            let valid = dragging.as_ref().is_some_and(|d| {
                d.binding.key.profession() == job && allowed(job, d.binding.key.id)
            });
            let border = if valid {
                SKY
            } else if hover {
                GOLD
            } else {
                BRASS
            };
            b.panel(rect, INK, border);
            if let Some(id) = member {
                let key = job.skill(id);
                let skill = six_profession_catalog()
                    .find(key)
                    .expect("valid chain member");
                b.icon(rect.shrink(3. * b.scale), key);
                response.dnd_set_drag_payload(Drag {
                    binding: Binding::default_for(skill),
                    slot: None,
                });
                if hover {
                    response.clone().on_hover_text(&skill.name);
                }
            } else {
                b.center(rect, 30., MUTED, "+");
            }
            let number = Rect::from_min_size(rect.min, vec2(23., 23.) * b.scale);
            b.panel(number, INK, border);
            b.center(number, 17., GOLD, n + 1);
            let dropped = response.dnd_release_payload::<Drag>();
            let candidate = dropped
                .map(|d| d.binding.key)
                .or_else(|| response.clicked().then_some(self.candidate).flatten());
            if let Some(key) = candidate {
                if key.profession() != job || !allowed(job, key.id) {
                    self.message = "该技能不支持加入连招，点「编辑连招」查看可用技能".into();
                } else {
                    change.save |= bar.assign_member(n, key.id);
                    self.message = "连招顺序已更新".into();
                    self.candidate = None;
                }
            } else if response.secondary_clicked() && member.is_some() {
                if bar.remove_member(n) {
                    self.message = "已移除该招式".into();
                    change.save = true;
                } else {
                    self.message = "连招至少保留一个招式".into();
                }
            }
        }
        b.text(1159., 477., 18., GOLD, "拖入替换     拖动换位     右键移除");
        let note = hud::note(self.selected.skill(), self.selected.variant, bar, keys);
        let text = b.paint.layout(note, b.font(18.), PAPER, 389. * b.scale);
        b.paint.galley(b.at(1159., 505.), text, PAPER);
    }
}
