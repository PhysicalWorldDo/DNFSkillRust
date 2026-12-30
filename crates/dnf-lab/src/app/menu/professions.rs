//! The job picker replaces the book so clicks cannot edit the underlying shortcuts.
use super::*;
use dnf_skills::ProfessionCatalog;

pub(super) fn family(job: u32) -> &'static str {
    match job {
        0 => "男鬼剑士",
        1 => "女格斗家",
        2 => "男神枪手",
        3 => "女魔法师",
        4 => "男圣职者",
        5 => "女神枪手",
        6 => "暗夜使者",
        7 => "男格斗家",
        8 => "男魔法师",
        9 => "黑暗武士",
        11 => "女鬼剑士",
        12 => "守护者",
        13 => "魔枪士",
        14 => "女圣职者",
        15 => "枪剑士",
        16 => "弓箭手",
        _ => "其他",
    }
}

struct Choice {
    profession: &'static ProfessionCatalog,
    available: usize,
}

impl Choice {
    fn id(&self) -> ProfessionKey {
        ProfessionKey::new(self.profession.job, self.profession.branch)
    }
}

pub(super) struct Picker {
    choices: Vec<Choice>,
}
impl Picker {
    pub(super) fn new(game: &Practice) -> Self {
        let mut choices: Vec<_> = six_profession_catalog()
            .professions
            .iter()
            .filter(|p| p.job != 10 && !p.skills.is_empty())
            .map(|p| Choice {
                profession: p,
                available: p
                    .skills
                    .iter()
                    .filter(|s| shortcuts::standalone(s) && game.supports(Binding::default_for(s)))
                    .count(),
            })
            .collect();
        choices.sort_by_key(Choice::id);
        Self { choices }
    }
}

impl Book {
    pub(in crate::app) fn dismiss_picker(&mut self) -> bool {
        self.picker.take().is_some()
    }

    pub(super) fn show_picker(
        &mut self,
        b: &mut Board<'_>,
        game: &mut Practice,
        sets: &mut Shortcuts,
    ) -> Change {
        let picker = self.picker.as_ref().unwrap();
        b.panel(b.area(96., 30., 1508., 896.), INK, BRASS);
        b.text(132., 79., 30., GOLD, "选择职业");
        b.text(
            315.,
            79.,
            20.,
            MUTED,
            "点击转职名称切换，保留各职业的技能栏和连招。",
        );
        b.text(
            1190.,
            78.,
            20.,
            PAPER,
            format!("共 {} 个转职", picker.choices.len()),
        );
        if b.button(
            "cancel-job",
            b.area(1360., 53., 212., 50.),
            "返回技能页  Esc",
            false,
        ) {
            self.dismiss_picker();
            return Change::default();
        }
        let mut chosen = None;
        // One row per job, including the branch-zero Dark Knight.
        for (row, group) in picker
            .choices
            .chunk_by(|a, b| a.profession.job == b.profession.job)
            .enumerate()
        {
            let y = 125. + 46.5 * row as f32;
            let job = group[0].profession.job;
            b.text(132., y + 20., 20., GOLD, family(job));
            for (col, choice) in group.iter().enumerate() {
                let p = choice.profession;
                let id = choice.id();
                let x = 310. + col as f32 * 254.;
                let rect = b.area(x, y, 246., 40.);
                let response =
                    b.ui.interact(rect, b.ui.make_persistent_id(("job", id)), Sense::click())
                        .on_hover_cursor(egui::CursorIcon::PointingHand);
                let status = if choice.available > 0 {
                    format!("{} 招", choice.available)
                } else {
                    "查阅".into()
                };
                let active = id == self.selected.key.profession();
                b.panel(
                    rect,
                    if active {
                        Color::from_rgb(96, 67, 34)
                    } else {
                        Color::from_rgb(34, 39, 49)
                    },
                    if active || response.hovered() {
                        GOLD
                    } else {
                        Color::from_rgb(77, 80, 87)
                    },
                );
                b.text(
                    x + 10.,
                    y + 20.,
                    17.,
                    MUTED,
                    format!("{}:{}", p.job, p.branch),
                );
                b.text(
                    x + 56.,
                    y + 20.,
                    19.,
                    if active { GOLD } else { PAPER },
                    &p.name,
                );
                b.center(
                    b.area(x + 180., y, 62., 40.),
                    16.,
                    if choice.available > 0 { SKY } else { MUTED },
                    status,
                );
                if response.clicked() {
                    chosen = Some(p);
                }
            }
        }
        b.text(
            132.,
            893.,
            19.,
            MUTED,
            "招数表示可配栏的主动技能。标注“查阅”的职业可浏览技能，保留当前试炼。",
        );
        let Some(p) = chosen else {
            return Change::default();
        };
        self.dismiss_picker();
        let job = ProfessionKey::new(p.job, p.branch);
        let bar = sets.bar(job);
        if job == self.selected.key.profession() {
            return Change::default();
        }
        let primary = bar
            .primary()
            .filter(|b| game.supports(*b))
            .or_else(|| {
                bar.slots
                    .iter()
                    .flatten()
                    .copied()
                    .find(|b| b.valid_for(job) && game.supports(*b))
            })
            .or_else(|| {
                p.skills
                    .iter()
                    .filter(|s| shortcuts::standalone(s))
                    .map(Binding::default_for)
                    .find(|b| game.supports(*b))
            });
        let mut next = Self::new(primary.unwrap_or_else(|| {
            Binding::default_for(
                p.skills
                    .iter()
                    .find(|s| shortcuts::standalone(s))
                    .unwrap_or(&p.skills[0]),
            )
        }));
        let mut change = Change::default();
        if let Some(binding) = primary
            && job != game.selected().key().profession()
        {
            match game.enter(binding.key, binding.variant, false) {
                Ok(()) => {
                    sets.last = job;
                    change.enter = true;
                    change.save = true;
                }
                Err(e) => next.message = format!("无法进入该试炼  {e}"),
            }
        }
        *self = next;
        change
    }
}
