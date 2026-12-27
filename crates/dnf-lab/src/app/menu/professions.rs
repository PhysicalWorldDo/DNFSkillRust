//! The job picker replaces the book while open so that text input and clicks
//! cannot edit the underlying shortcuts.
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
    search: String,
    available: usize,
}

impl Choice {
    fn matches(&self, query: &str) -> bool {
        let p = self.profession;
        if query.contains(':') {
            if let Ok(key) = query.parse::<SkillKey>() {
                return key.profession() == self.id() && p.find(key.id).is_some();
            }
            return format!("{}:{}", p.job, p.branch).starts_with(query);
        }
        if let Ok(job) = query.parse::<u32>() {
            return p.job == job;
        }
        query
            .split_whitespace()
            .all(|part| self.search.contains(part))
    }
    fn id(&self) -> ProfessionKey {
        ProfessionKey::new(self.profession.job, self.profession.branch)
    }
}

pub(super) struct Picker {
    choices: Vec<Choice>,
    pub(super) query: String,
    focus: bool,
}
impl Picker {
    pub(super) fn new(game: &Practice) -> Self {
        let mut choices: Vec<_> = six_profession_catalog()
            .professions
            .iter()
            .filter(|p| p.job != 10 && !p.skills.is_empty())
            .map(|p| Choice {
                profession: p,
                search: format!("{} {} {}", family(p.job), p.name, p.slug).to_lowercase(),
                available: p
                    .skills
                    .iter()
                    .filter(|s| shortcuts::standalone(s) && game.supports(Binding::default_for(s)))
                    .count(),
            })
            .collect();
        choices.sort_by_key(Choice::id);
        Self {
            choices,
            query: String::new(),
            focus: true,
        }
    }
}

impl Book {
    pub(in crate::app) fn dismiss_picker(&mut self, ctx: &egui::Context) -> bool {
        if self.picker.take().is_none() {
            return false;
        }
        ctx.memory_mut(|m| m.surrender_focus(egui::Id::unique("profession-query")));
        true
    }

    pub(super) fn show_picker(
        &mut self,
        b: &mut Board<'_>,
        game: &mut Practice,
        sets: &mut Shortcuts,
    ) -> Change {
        let picker = self.picker.as_mut().unwrap();
        b.panel(b.area(96., 30., 1508., 896.), INK, BRASS);
        b.text(132., 79., 30., GOLD, "选择职业");
        let field = b.area(328., 54., 686., 48.);
        b.panel(field, Color::from_rgb(12, 16, 23), BRASS);
        let text = egui::TextEdit::singleline(&mut picker.query)
            .id(egui::Id::unique("profession-query"))
            .font(b.font(20.))
            .hint_text("搜索职业、转职名、职业编号或完整技能键")
            .desired_width(field.width())
            .frame(egui::Frame::NONE);
        let response = b.ui.put(field.shrink2(vec2(12., 6.) * b.scale), text);
        if std::mem::take(&mut picker.focus) {
            response.request_focus();
        }
        if !picker.query.is_empty()
            && b.button("clear-job", b.area(1022., 54., 48., 48.), "×", false)
        {
            picker.query.clear();
            response.request_focus();
        }
        let query = picker.query.trim().replace('：', ":").to_lowercase();
        let results: Vec<_> = picker
            .choices
            .iter()
            .filter(|c| c.matches(&query))
            .collect();
        b.text(
            1100.,
            78.,
            20.,
            PAPER,
            format!("{} / {} 个转职", results.len(), picker.choices.len()),
        );
        if b.button(
            "cancel-job",
            b.area(1360., 53., 212., 50.),
            "返回技能页  Esc",
            false,
        ) {
            self.dismiss_picker(b.ui.ctx());
            return Change::default();
        }
        let mut chosen = None;
        if results.len() == 1 && b.ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            chosen = Some(results[0].profession);
        }
        if results.is_empty() {
            b.center(
                b.area(130., 126., 1440., 680.),
                24.,
                MUTED,
                "没有匹配的职业，请更换关键词",
            );
        }
        // One row per job, including the branch-zero Dark Knight.
        for (row, group) in results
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
        b.text(1190., 893., 18., MUTED, "唯一匹配时，按回车选择");
        let Some(p) = chosen else {
            return Change::default();
        };
        self.dismiss_picker(b.ui.ctx());
        let job = ProfessionKey::new(p.job, p.branch);
        let bar = sets.bar(job);
        let target = query.parse::<SkillKey>().ok().and_then(|k| p.find(k.id));
        if job == self.selected.key.profession() && target.is_none() {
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
        if let Some(skill) = target {
            next.pick(skill, bar);
            next.kind = if skill.kind == SkillKind::Active {
                CatalogKindFilter::Active
            } else {
                CatalogKindFilter::Passive
            };
            next.search = skill.key().to_string();
        }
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
