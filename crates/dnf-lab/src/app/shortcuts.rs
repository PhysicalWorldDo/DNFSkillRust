//! Each profession owns a separate, ordered pair of seven-slot rows.
use super::*;
use dnf_core::ProfessionKey;
use egui::Key;
use serde::{Deserialize, Serialize};
use std::{fs, path::Path};

pub(super) const KEYS: [Key; 14] = [
    Key::Q,
    Key::W,
    Key::E,
    Key::R,
    Key::T,
    Key::Y,
    Key::U,
    Key::A,
    Key::S,
    Key::D,
    Key::F,
    Key::G,
    Key::H,
    Key::J,
];

pub(super) const PRIMARY: usize = 7;

// Inputs served directly by the actor keep their active tree entry, but
// have neither a shortcut variant nor a separate replay. A no-cast-route
// alone says nothing about whether the input is implemented.
pub(super) fn manual_command(skill: &SkillRecord) -> Option<(&'static str, &'static str)> {
    match (skill.job, skill.branch, skill.skill) {
        (14, 5, 169) => Some((
            "按住 ↓ + C",
            "向后小跳，消耗 1 MP。\n学习强化后跳后，施放技能、被击或倒地时可后跳并获得 0.8 秒无敌。\n中断技能后冷却 40 秒，被击或倒地时冷却 30 秒。",
        )),
        _ => None,
    }
}

pub(super) fn standalone(skill: &SkillRecord) -> bool {
    skill.kind == SkillKind::Active && !skill.is_linked_active() && manual_command(skill).is_none()
}

pub(super) fn demo_source(skill: &SkillRecord, variant: u32) -> Option<&'static SkillRecord> {
    let id = skill.controls().demonstration(variant)?;
    six_profession_catalog()
        .find(skill.key().profession().skill(id))
        .filter(|source| standalone(source))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Binding {
    pub key: SkillKey,
    pub variant: u32,
}

impl Binding {
    pub fn default_for(s: &SkillRecord) -> Self {
        Self {
            key: s.key(),
            variant: s.controls().selected,
        }
    }
    // Browsing a catalog record does not imply it can start a session.
    pub fn playable(self) -> bool {
        self.key.job != 10
            && dnf_skills::registry::available(self.key, self.variant)
            && (self.skill().is_legacy() || (self.variant as usize) < self.skill().scenario_count())
    }
    pub fn valid_for(self, profession: ProfessionKey) -> bool {
        self.key.profession() == profession && self.playable() && standalone(self.skill())
    }
    pub fn skill(self) -> &'static SkillRecord {
        six_profession_catalog()
            .find(self.key)
            .expect("validated binding")
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Bar {
    pub profession: ProfessionKey,
    pub slots: [Option<Binding>; KEYS.len()],
    #[serde(default)]
    pub chain: Vec<u32>,
}

impl Bar {
    pub fn preset(profession: ProfessionKey) -> Self {
        // Q–U utility / setup, A–J direct attacks. Keep the signature move on A.
        let ids = match (profession.job, profession.branch) {
            (0, 1) => [46, 8, 67, 105, 107, 108, 109, 9, 68, 72, 73, 97, 235, 114],
            (0, 2) => [5, 25, 36, 41, 44, 75, 82, 60, 111, 96, 240, 263, 264, 343],
            (0, 3) => [46, 64, 65, 23, 24, 40, 76, 103, 79, 81, 237, 278, 279, 345],
            (0, 4) => [20, 32, 47, 50, 52, 57, 62, 21, 22, 74, 99, 100, 234, 338],
            (0, 5) => [
                282, 283, 285, 287, 288, 291, 293, 284, 292, 294, 295, 297, 302, 344,
            ],
            (1, 2) => [5, 6, 46, 4, 20, 37, 80, 1, 19, 68, 82, 83, 102, 124],
            _ => {
                let mut skills: Vec<_> = six_profession_catalog()
                    .profession(profession.job, profession.branch)
                    .into_iter()
                    .flat_map(|p| &p.skills)
                    .filter(|s| Binding::default_for(s).valid_for(profession))
                    .collect();
                skills.sort_by_key(|s| (s.required, s.skill));
                let mut slots = [None; KEYS.len()];
                // Small batches start on A and leave unfilled slots empty.
                for (i, skill) in (PRIMARY..KEYS.len()).chain(0..PRIMARY).zip(skills) {
                    slots[i] = Some(Binding::default_for(skill));
                }
                return Self {
                    profession,
                    slots,
                    chain: Vec::new(),
                };
            }
        };
        let slots = ids.map(|id| {
            let s = six_profession_catalog()
                .find(profession.skill(id))
                .expect("preset skill");
            Some(Binding::default_for(s))
        });
        Self {
            profession,
            slots,
            chain: dnf_skills::chain::default_chain(profession).to_vec(),
        }
    }
    pub fn assign_member(&mut self, index: usize, id: u32) -> bool {
        if index >= 4
            || !dnf_skills::chain::allowed(self.profession, id)
            || self.chain.get(index) == Some(&id)
        {
            return false;
        }
        if let Some(old) = self.chain.iter().position(|&n| n == id) {
            let to = index.min(self.chain.len() - 1);
            if old == to {
                return false;
            }
            self.chain.swap(old, to);
        } else if index >= self.chain.len() {
            self.chain.push(id);
        } else {
            self.chain[index] = id;
        }
        true
    }
    pub fn remove_member(&mut self, index: usize) -> bool {
        if self.chain.len() <= 1 || index >= self.chain.len() {
            return false;
        }
        self.chain.remove(index);
        true
    }
    pub fn index(&self, key: SkillKey) -> Option<usize> {
        self.slots
            .iter()
            .position(|slot| slot.is_some_and(|b| b.key == key))
    }
    pub fn primary(&self) -> Option<Binding> {
        self.slots[PRIMARY]
            .into_iter()
            .chain(self.slots.iter().flatten().copied())
            .find(|b| b.valid_for(self.profession))
            .or_else(|| Self::preset(self.profession).slots[PRIMARY])
    }
    pub fn bind(&mut self, index: usize, b: Binding) -> bool {
        if index >= KEYS.len() || !b.valid_for(self.profession) || self.slots[index] == Some(b) {
            return false;
        }
        if let Some(old) = self.index(b.key) {
            self.slots.swap(old, index);
        }
        self.slots[index] = Some(b);
        true
    }
    pub fn swap(&mut self, from: usize, to: usize) -> bool {
        if from >= KEYS.len() || to >= KEYS.len() || from == to || self.slots[from].is_none() {
            return false;
        }
        self.slots.swap(from, to);
        true
    }
    pub fn clear(&mut self, index: usize) -> bool {
        self.slots.get_mut(index).and_then(Option::take).is_some()
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Shortcuts {
    version: u32,
    pub last: ProfessionKey,
    bars: Vec<Bar>,
}
impl Default for Shortcuts {
    fn default() -> Self {
        let bars = six_profession_catalog()
            .professions
            .iter()
            .filter(|p| p.job != 10)
            .map(|p| Bar::preset(ProfessionKey::new(p.job, p.branch)))
            .collect();
        Self {
            version: 1,
            last: BLOOD_SWORD_KEY.profession(),
            bars,
        }
    }
}
impl Shortcuts {
    pub fn bar(&self, p: ProfessionKey) -> &Bar {
        self.bars
            .iter()
            .find(|b| b.profession == p)
            .expect("validated profession")
    }
    pub fn bar_mut(&mut self, p: ProfessionKey) -> &mut Bar {
        self.bars
            .iter_mut()
            .find(|b| b.profession == p)
            .expect("validated profession")
    }
    pub fn load(path: &Path) -> Result<Self> {
        let bytes = match fs::read(path) {
            Ok(data) => data,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(e) => return Err(e.into()),
        };
        Self::decode(&bytes)
    }
    fn decode(bytes: &[u8]) -> Result<Self> {
        let mut saved: Self = serde_json::from_slice(bytes)?;
        let catalog = six_profession_catalog();
        anyhow::ensure!(saved.version == 1, "技能栏版本不符");
        let mut jobs = std::collections::BTreeSet::new();
        for bar in &mut saved.bars {
            let p = bar.profession;
            anyhow::ensure!(
                p.job != 10 && catalog.profession(p.job, p.branch).is_some() && jobs.insert(p),
                "技能栏职业无效"
            );
            let mut skills = std::collections::BTreeSet::new();
            if bar.chain.is_empty() {
                bar.chain = dnf_skills::chain::default_chain(p).to_vec();
            }
            anyhow::ensure!(
                bar.chain.len() <= 4
                    && bar
                        .chain
                        .iter()
                        .enumerate()
                        .all(|(i, &id)| !bar.chain[..i].contains(&id)
                            && dnf_skills::chain::allowed(p, id)),
                "无效的技能连招"
            );
            for slot in &mut bar.slots {
                let Some(b) = *slot else { continue };
                // A reclassified skill must not invalidate the user's other
                // slots or become the initial selection on the next launch.
                if b.key.profession() == p
                    && catalog
                        .find(b.key)
                        .is_some_and(SkillRecord::is_linked_active)
                {
                    *slot = None;
                    continue;
                }
                anyhow::ensure!(
                    b.valid_for(p) && skills.insert(b.key),
                    "无效的技能栏条目 {}",
                    b.key
                );
            }
        }
        anyhow::ensure!(jobs.contains(&saved.last), "上次职业无效");
        // Version 1 files predate the extended catalog. Keep empty slots,
        // variants and custom chains intact, regardless of the original order.
        for p in &catalog.professions {
            let key = ProfessionKey::new(p.job, p.branch);
            if p.job != 10 && !jobs.contains(&key) {
                saved.bars.push(Bar::preset(key));
            }
        }
        saved.bars.sort_by_cached_key(|bar| {
            catalog
                .professions
                .iter()
                .position(|p| (p.job, p.branch) == (bar.profession.job, bar.profession.branch))
        });
        Ok(saved)
    }
    pub fn save(&self, path: &Path) -> Result<()> {
        // Do not freeze an empty, catalog-only bar into the user's file.
        // A later batch can then supply its first real preset.
        let mut saved = self.clone();
        saved
            .bars
            .retain(|bar| bar.profession == self.last || bar.primary().is_some());
        super::write_settings(path, &saved)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const RED: ProfessionKey = ProfessionKey::new(0, 3);
    const BLUE: ProfessionKey = ProfessionKey::new(0, 4);

    #[test]
    fn editing_the_combo_accepts_only_unique_supported_members() {
        let mut sets = Shortcuts::default();
        let other = sets.bar(BLUE).clone();
        for p in &six_profession_catalog().professions {
            let key = ProfessionKey::new(p.job, p.branch);
            let b = sets.bar(key);
            assert_eq!(b.chain, dnf_skills::chain::default_chain(key));
            assert!(
                b.chain
                    .iter()
                    .all(|&id| dnf_skills::chain::allowed(key, id))
            );
        }
        let bar = sets.bar_mut(RED);
        assert!(!bar.assign_member(0, 452));
        assert!(!bar.assign_member(0, 174));
        assert!(!bar.assign_member(4, 77));
        assert!(bar.assign_member(0, 77));
        assert!(bar.assign_member(1, 77));
        assert_eq!(bar.chain, [5, 77, 20, 65]);
        assert!(bar.remove_member(2));
        assert_eq!(bar.chain, [5, 77, 65]);
        assert!(bar.assign_member(3, 46));
        for _ in 0..3 {
            assert!(bar.remove_member(0));
        }
        assert!(!bar.remove_member(0));
        assert_eq!(bar.chain, [46]);
        assert_eq!(sets.bar(BLUE), &other);
    }

    #[test]
    fn every_default_shortcut_is_distinct_active_and_has_a_real_variant() {
        let set = Shortcuts::default();
        for p in &six_profession_catalog().professions {
            let job = ProfessionKey::new(p.job, p.branch);
            let bar = set.bar(job);
            let mut ids = std::collections::BTreeSet::new();
            let count = p
                .skills
                .iter()
                .filter(|s| Binding::default_for(s).valid_for(job))
                .count();
            assert_eq!(bar.slots.iter().flatten().count(), count.min(KEYS.len()));
            assert_eq!(bar.primary().is_some(), count > 0);
            for b in bar.slots.into_iter().flatten() {
                assert!(ids.insert(b.key));
                assert_eq!(b.key.profession(), job);
                let s = six_profession_catalog().find(b.key).unwrap();
                assert_eq!(s.kind, SkillKind::Active);
                assert!(!s.is_linked_active());
                assert!((b.variant as usize) < s.controls().tags.len());
            }
        }
        assert_eq!(set.bar(RED).slots[7].unwrap().key.id, 103);
    }

    #[test]
    fn chaser_can_be_bound_while_its_demo_still_uses_punto_wave() {
        let chaser = six_profession_catalog()
            .find(SkillKey::new(3, 3, 320))
            .unwrap();
        let b = Binding::default_for(chaser);
        assert!(b.valid_for(b.key.profession()));
        assert_eq!(
            demo_source(chaser, 0).unwrap().key(),
            SkillKey::new(3, 3, 66)
        );
    }

    #[test]
    fn linked_actives_never_become_shortcuts_or_replace_the_saved_primary() {
        let mut saved = Shortcuts::default();
        let original = saved.bar(RED).clone();
        let mut linked = 0;
        for s in six_profession_catalog()
            .skills()
            .filter(|s| s.is_linked_active())
        {
            let b = Binding::default_for(s);
            let job = b.key.profession();
            let source = demo_source(s, b.variant).unwrap();
            assert_eq!(source.key().profession(), job);
            assert_eq!(Some(source.skill), s.controls().primary);
            assert!(!b.valid_for(job));
            let bar = saved.bar_mut(job);
            assert!(bar.index(b.key).is_none());
            assert!(!bar.bind(PRIMARY, b));
            bar.slots[PRIMARY] = Some(b);
            assert_ne!(bar.primary(), Some(b));
            saved.last = job;
            linked += 1;
        }
        let loaded = Shortcuts::decode(&serde_json::to_vec(&saved).unwrap()).unwrap();
        assert_eq!(loaded.bar(RED), &original);
        for bar in &loaded.bars {
            assert!(
                bar.slots
                    .iter()
                    .flatten()
                    .all(|b| !b.skill().is_linked_active())
            );
            if saved.bar(bar.profession).slots[PRIMARY]
                .is_some_and(|b| b.skill().is_linked_active())
            {
                assert!(bar.slots[PRIMARY].is_none());
                assert!(bar.primary().is_some_and(|b| b.valid_for(bar.profession)));
            }
        }
        eprintln!("checked {linked} linked active records");
    }

    #[test]
    fn migration_adds_only_missing_professions_and_preserves_a_cleared_bar() {
        let mut old = Shortcuts::default();
        old.bars
            .retain(|bar| bar.profession == BLUE || bar.profession == RED);
        old.bars.reverse();
        old.last = BLUE;
        old.bar_mut(BLUE).slots.fill(None);
        old.bar_mut(RED).slots[7].as_mut().unwrap().variant = 2;
        old.bar_mut(RED).chain = vec![77];
        let upgraded = Shortcuts::decode(&serde_json::to_vec(&old).unwrap()).unwrap();
        assert_eq!(upgraded.last, BLUE);
        assert_eq!(upgraded.bars.len(), Shortcuts::default().bars.len());
        assert_eq!(upgraded.bar(RED), old.bar(RED));
        assert_eq!(upgraded.bar(BLUE), old.bar(BLUE));
        assert_eq!(upgraded.bar(BLUE).primary(), Bar::preset(BLUE).primary());
        let striker = ProfessionKey::new(1, 2);
        assert_eq!(upgraded.bar(striker), &Bar::preset(striker));
        old.bars.push(old.bar(RED).clone());
        assert!(Shortcuts::decode(&serde_json::to_vec(&old).unwrap()).is_err());
    }

    #[test]
    fn dragging_an_existing_skill_swaps_and_keeps_its_variant_and_other_jobs() {
        let mut set = Shortcuts::default();
        let untouched = set.bar(BLUE).clone();
        let bar = set.bar_mut(RED);
        let original = bar.slots[0];
        let sword = Binding {
            key: RED.skill(103),
            variant: 2,
        };
        assert!(bar.bind(0, sword));
        assert_eq!(bar.slots[7], original);
        assert_eq!(bar.slots[0], Some(sword));
        assert!(bar.clear(4));
        assert!(bar.swap(0, 4));
        assert_eq!(bar.slots[0], None);
        assert_eq!(bar.slots[4], Some(sword));
        let before = bar.clone();
        assert!(!bar.bind(
            0,
            Binding {
                key: RED.skill(174),
                variant: 0
            }
        ));
        assert!(!bar.bind(
            0,
            Binding {
                key: BLUE.skill(21),
                variant: 0
            }
        ));
        assert!(!bar.bind(
            0,
            Binding {
                key: RED.skill(103),
                variant: 10
            }
        ));
        assert!(!bar.swap(1, KEYS.len()));
        assert_eq!(*bar, before);
        assert_eq!(*set.bar(BLUE), untouched);
    }

    #[test]
    fn a_saved_layout_round_trips_empty_slots_job_and_variants_and_rejects_invalid_data() {
        let path = std::env::temp_dir().join(format!("lab-layout-{}.json", std::process::id()));
        assert!(!path.exists());
        let mut set = Shortcuts::load(&path).unwrap();
        set.last = BLUE;
        let bar = set.bar_mut(RED);
        assert!(bar.clear(3));
        assert!(bar.assign_member(0, 77));
        assert!(bar.bind(
            7,
            Binding {
                key: RED.skill(103),
                variant: 1
            }
        ));
        set.save(&path).unwrap();
        assert_eq!(Shortcuts::load(&path).unwrap(), set);
        let mut invalid = Shortcuts::load(&path).unwrap();
        invalid.bar_mut(RED).chain = vec![77, 77];
        std::fs::write(&path, serde_json::to_vec(&invalid).unwrap()).unwrap();
        assert!(Shortcuts::load(&path).is_err());
        set.save(&path).unwrap();
        assert_eq!(Shortcuts::load(&path).unwrap(), set);
        set.bar_mut(BLUE).slots[2] = set.bar(RED).slots[7];
        std::fs::write(&path, serde_json::to_vec(&set).unwrap()).unwrap();
        assert!(Shortcuts::load(&path).is_err());
        std::fs::remove_file(path).unwrap();
    }
}
