use crate::{Input, Media, Scenario, ScenarioError};
use dnf_catalog::{SkillKey, SkillKind, SkillRecord};
use dnf_sim::{
    Pose,
    rule::Request,
    world::{Actor, Settings, Target, World, edge, lane},
};
use dnf_skills::{
    profile::{prepare_actor, profile},
    registry::{REGISTRY, registered},
};
use serde_json::Value;
use std::{collections::BTreeMap, sync::Arc};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum SessionError {
    #[error(transparent)]
    Scene(#[from] ScenarioError),
    #[error("无效的训练参数 {0}")]
    Option(&'static str),
    #[error("缺少技能脚本 {0}")]
    Missing(SkillKey),
}

pub struct Session {
    media: Arc<Media>,
    initial: Settings,
    scene: Scenario,
    world: World,
    cursor: usize,
}
impl Session {
    pub fn new(media: Arc<Media>, scene: Scenario) -> Result<Self, SessionError> {
        let initial = settings(&scene)?;
        if !media.scripts.skills.contains_key(&scene.key) {
            return Err(SessionError::Missing(scene.key));
        }
        let world = World::new(media.clone(), &REGISTRY, initial.clone());
        Ok(Self {
            media,
            initial,
            world,
            scene,
            cursor: 0,
        })
    }
    pub fn world(&self) -> &World {
        &self.world
    }
    pub fn events(&self) -> &[dnf_sim::world::Event] {
        self.world.events()
    }
    pub fn drain_events(&mut self) -> Vec<dnf_sim::world::Event> {
        self.world.take_events()
    }
    pub fn scene(&self) -> &Scenario {
        &self.scene
    }
    pub fn media(&self) -> &Arc<Media> {
        &self.media
    }
    pub fn input(&mut self, key: &str, down: bool) -> bool {
        self.world.input(key, down)
    }
    pub fn clear_taps(&mut self) {
        self.world.clear_taps();
    }
    pub fn refresh_cooldowns(&mut self) {
        self.world.refresh_cooldowns();
    }
    pub fn advance(&mut self, ms: f64) {
        self.world.advance(ms);
    }
    fn request(&self, key: SkillKey, variant: u32) -> Option<Request> {
        let s = registered(key)?;
        // A linked active keeps its tree type, but its only demonstrated
        // input belongs to the primary skill. It has no separate shortcut.
        if s.is_linked_active()
            || variant as usize >= s.controls().tags.len()
            || !self.media.scripts.skills.contains_key(&key)
        {
            return None;
        }
        Some(Request {
            key,
            variant,
            level: s.level,
            linked: false,
            finish: false,
        })
    }
    pub fn select(&mut self, key: SkillKey, variant: u32) -> bool {
        self.request(key, variant)
            .is_some_and(|r| self.world.select(r))
    }
    pub fn press_skill(&mut self, key: SkillKey, variant: u32) -> bool {
        registered(key).is_some_and(|s| s.kind == SkillKind::Active)
            && self
                .request(key, variant)
                .is_some_and(|r| self.world.press_skill(r))
    }
    pub fn configure_chain(&mut self, order: &[u32], delay: f64) -> Result<(), SessionError> {
        let p = self.scene.key.profession();
        if !(1..=4).contains(&order.len())
            || !(0.0..=5000.).contains(&delay)
            || delay.fract() != 0.
            || order
                .iter()
                .enumerate()
                .any(|(i, &id)| order[..i].contains(&id) || !dnf_skills::chain::allowed(p, id))
        {
            return Err(SessionError::Option("chain"));
        }
        self.world.configure_chain(order.to_vec(), delay);
        Ok(())
    }
    pub fn reset(&mut self) {
        self.world = World::new(self.media.clone(), &REGISTRY, self.initial.clone());
        self.cursor = 0;
    }
    pub fn replay(&mut self) {
        self.reset();
        self.play_to(self.scene.until);
    }
    pub fn play_to(&mut self, until: f64) {
        while let Some(row) = self.scene.inputs.get(self.cursor)
            && row.time <= until
        {
            self.world.advance((row.time - self.world.time()).max(0.));
            if let Some(request) = self.paired_input(row) {
                if row.down {
                    self.world.press_skill(request);
                } else {
                    self.world.input("A", false);
                }
            } else {
                dispatch(&mut self.world, row);
            }
            self.cursor += 1;
        }
        self.world.advance((until - self.world.time()).max(0.));
    }

    /// Two native button presses use the same selection, preconditions and
    /// resource checks as the free practice bar. An input cannot specify an
    /// arbitrary skill ID or make a prerequisite disappear.
    fn paired_input(&self, row: &Input) -> Option<Request> {
        if !matches!(row.key.as_str(), "lead" | "follow") {
            return None;
        }
        let key = self.scene.key;
        let variant = self.scene.variant();
        let record = registered(key)?;
        let source = if record.kind == SkillKind::Passive {
            let primary = passive_pair_primary(record, variant)?;
            self.media
                .scripts
                .skills
                .contains_key(&primary.key())
                .then_some(primary)?
        } else {
            record
        };
        let live = &source.manifest["live"];
        let route = if live.is_array() {
            live.get(variant as usize)?
        } else {
            live
        };
        let id = u32::try_from(route["requires"]["lead"].as_u64()?).ok()?;
        if row.key == "lead" {
            let lead = key.profession().skill(id);
            self.request(lead, registered(lead)?.controls().selected)
        } else {
            // Keep the passive as the selection. The rule checks its preset
            // and the primary's level, then applies the primary's prerequisite.
            self.request(key, variant)
        }
    }
}

/// Impact Smash was observed only on the first Smash route. A passive's
/// primary alone does not establish which earlier input was actually used.
fn passive_pair_primary(skill: &SkillRecord, variant: u32) -> Option<&'static SkillRecord> {
    if skill.key() != SkillKey::new(13, 1, 50)
        || variant != 0
        || skill.controls().selected != 0
        || skill.controls().demo.as_deref() != Some(&[48])
    {
        return None;
    }
    let primary = registered(skill.key().profession().skill(skill.controls().primary?))?;
    if primary.skill != 48 || primary.kind != SkillKind::Active || primary.controls().selected != 0
    {
        return None;
    }
    let proof = &skill.manifest["live_passive"];
    let pair = primary.manifest["observation"]["pairs"].get(0)?;
    let route = primary.manifest["live"].get(0)?;
    let requires = &route["requires"];
    let entry = pair["entry_seq"].as_u64()?;
    let applied = proof["seq"].as_u64()?;
    let digest = pair["sha256"].as_str()?;
    (proof["kind"] == "damage_spec"
        && proof["skill"] == skill.skill
        && proof["level"] == skill.level
        && proof["primary"] == primary.skill
        && proof["lead"] == 2
        && pair["first"] == "13:1:2"
        && pair["op"] == "follow"
        && requires["method"] == "follow"
        && requires["lead"] == proof["lead"]
        && requires["entry_seq"] == entry
        && proof["entry_seq"] == entry
        && entry > 0
        && entry < applied
        && applied < pair["idle_seq"].as_u64()?
        && digest.len() == 64
        && digest.bytes().all(|b| b.is_ascii_hexdigit())
        && proof["sha256"] == digest)
        .then_some(primary)
}

#[test]
fn paired_passive_must_match_the_observed_primary_entry() {
    let Some(skill) = dnf_catalog::six_profession_catalog().find(SkillKey::new(13, 1, 50)) else {
        return;
    };
    let Some(proof) = skill.manifest.get("live_passive") else {
        eprintln!("SKIP no paired passive in this catalog batch");
        return;
    };
    let primary = registered(SkillKey::new(13, 1, 48)).unwrap();
    let pair = &primary.manifest["observation"]["pairs"][0];
    assert_eq!(
        passive_pair_primary(skill, 0).map(SkillRecord::key),
        Some(primary.key())
    );
    assert!(passive_pair_primary(skill, 1).is_none());
    for (field, value) in [
        (
            "sha256",
            primary.manifest["observation"]["pairs"][1]["sha256"].clone(),
        ),
        ("entry_seq", proof["seq"].clone()),
        ("seq", pair["entry_seq"].clone()),
        ("seq", pair["idle_seq"].clone()),
        ("lead", 41.into()),
        ("primary", 2.into()),
        ("kind", "listener".into()),
    ] {
        let mut bad = skill.clone();
        bad.manifest["live_passive"][field] = value;
        assert!(passive_pair_primary(&bad, 0).is_none(), "{field}");
    }
}

fn dispatch(w: &mut World, row: &Input) {
    let p = &row.params;
    match row.key.as_str() {
        "target" => {
            if let (Some(id), Some(x), Some(y)) =
                (p["id"].as_str(), p["x"].as_f64(), p["y"].as_f64())
            {
                w.move_target(id, x, y, p["z"].as_f64().unwrap_or(0.));
            }
        }
        "damage" if row.down => {
            w.incoming(
                p["amount"].as_i64().unwrap_or(100),
                p["interrupt"].as_bool().unwrap_or(true),
                p["behind"].as_bool().unwrap_or(false),
            );
        }
        _ => {
            w.input(&row.key, row.down);
        }
    }
}

fn settings(scene: &Scenario) -> Result<Settings, SessionError> {
    let k = scene.key;
    let s = registered(k).ok_or(ScenarioError::Unknown(k))?;
    let variant = scene.variant();
    if variant as usize >= s.controls().tags.len() {
        return Err(ScenarioError::Variant(k, variant).into());
    }
    let p = profile(k.profession()).ok_or(ScenarioError::Unknown(k))?;
    let o = &scene.options;
    let level = o["level"].as_u64().unwrap_or(s.level as u64) as u32;
    let selection = Request {
        key: k,
        level,
        variant,
        linked: false,
        finish: false,
    };
    let pose = Pose {
        x: o["x"].as_f64().unwrap_or(613.),
        y: o["y"].as_f64().unwrap_or(255.),
        z: o["z"].as_f64().unwrap_or(0.),
        dir: if o["dir"].as_f64().is_some_and(|x| x < 0.) {
            -1
        } else {
            1
        },
    };
    let mut stats = if o["stats"].is_object() {
        serde_json::from_value(o["stats"].clone()).map_err(|_| SessionError::Option("stats"))?
    } else {
        dnf_sim::damage::TrialStats::default()
    };
    if !o["stats"]["physical"].is_number() {
        stats.physical = p.physical as f32;
    }
    if !o["stats"]["strength"].is_number() {
        stats.strength = p.strength as f32;
    }
    if k.job == 0 && !o["stats"]["independentBonus"].is_number() {
        stats.independent_bonus = 191.;
    }
    if stats.divisor <= 0. || !(0.0..=1.).contains(&stats.reduction) {
        return Err(SessionError::Option("stats"));
    }
    let mut actor = Actor {
        stats,
        pose,
        previous: pose,
        hp: o["hp"].as_i64().unwrap_or(10000),
        mp: o["mp"].as_i64().unwrap_or(10000),
        cubes: o["cubes"].as_i64().unwrap_or(100),
        speed: o["speed"].as_f64().unwrap_or(s.controls().speed),
        weapon: o["weapon"].as_str().unwrap_or(p.weapon).into(),
        pose_since: -o["idleMs"].as_f64().unwrap_or(0.),
        ..Default::default()
    };
    if let Some(map) = o["passives"].as_object() {
        for (key, v) in map {
            actor.passives.insert(
                key.parse().map_err(|_| SessionError::Option("passives"))?,
                v.as_u64().ok_or(SessionError::Option("passives"))? as u32,
            );
        }
    }
    prepare_actor(&mut actor, selection);
    let mut targets: Vec<Target> = Vec::new();
    let fallback = [Value::Null];
    for (i, t) in o["targets"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or(&fallback)
        .iter()
        .enumerate()
    {
        let at = Pose {
            x: edge(
                t["x"]
                    .as_f64()
                    .unwrap_or(pose.x + pose.dir as f64 * t["dx"].as_f64().unwrap_or(100.)),
            ),
            y: lane(
                t["y"]
                    .as_f64()
                    .unwrap_or(pose.y + t["dy"].as_f64().unwrap_or(0.)),
            ),
            z: t["z"].as_f64().unwrap_or(0.).max(0.),
            dir: if t["dir"].as_f64().unwrap_or(-1.) < 0. {
                -1
            } else {
                1
            },
        };
        let id = t["id"]
            .as_str()
            .map(str::to_owned)
            .unwrap_or_else(|| (i + 1).to_string());
        let hp = t["hp"].as_i64().unwrap_or(4_736_410_111);
        if hp <= 0 || targets.iter().any(|t| t.id == id) {
            return Err(SessionError::Option("targets"));
        }
        let mut target = Target::new(id, at, hp, t["mode"].as_str().unwrap_or("bag").into());
        if let Some(d) = t["defence"].as_f64() {
            if !(0.0..=1.).contains(&d) {
                return Err(SessionError::Option("defence"));
            }
            target.defence = Some(d as f32);
        }
        target.evasion = t["evasion"].as_f64().unwrap_or(0.).clamp(0., 1.);
        target.control_immune = t["controlImmune"].as_bool().unwrap_or(false);
        if t["box"].is_array() {
            target.hull = serde_json::from_value(t["box"].clone())
                .map_err(|_| SessionError::Option("box"))?;
        }
        if let Some(v) = t.get("velocity") {
            target.external = true;
            target.velocity = ["x", "y", "z"].map(|k| v[k].as_f64().unwrap_or(0.));
        }
        targets.push(target);
    }
    let step_ms = o["stepMs"]
        .as_f64()
        .unwrap_or(if (k.job, k.branch, k.id) == (1, 2, 123) {
            18.5
        } else {
            19.5
        });
    if !(1.0..=25.).contains(&step_ms) {
        return Err(SessionError::Option("stepMs"));
    }
    let update_steps: Vec<f64> = if let Some(v) = o.get("updateSteps") {
        let steps: Vec<f64> =
            serde_json::from_value(v.clone()).map_err(|_| SessionError::Option("updateSteps"))?;
        if steps.is_empty() || steps.iter().any(|n| *n < 1. || n.fract() != 0.) {
            return Err(SessionError::Option("updateSteps"));
        }
        steps
    } else {
        vec![]
    };
    let mut initial = BTreeMap::new();
    if let Some(state) = o["state"].as_str() {
        initial.insert("explicitState", 1.);
        if state == "down" {
            initial.insert("down", 1.);
        }
    }
    if let Some(speed) = o["castSpeed"].as_f64() {
        initial.insert("castSpeed", speed.clamp(25., 400.));
    }
    if o["prepared"] == false {
        initial.insert("unprepared", 1.);
    }
    for k in [
        "waveAttack",
        "thirst",
        "pvp",
        "scenery",
        "unlimitedMp",
        "unlimitedCubes",
    ] {
        if o[k] == true {
            initial.insert(k, 1.);
        }
    }
    if let Some(n @ 0..=2) = o["intension"].as_u64() {
        initial.insert("intension", (n + 1) as f64);
    }
    if let Some(n) = o["brands"].as_f64() {
        initial.insert("initialBrands", n.clamp(0., 5.) + 1.);
    }
    if o["waveAttack"] == false {
        initial.insert("waveDisabled", 1.);
    }
    for name in ["waveDue", "boltDue"] {
        if let Some(ms) = o[name].as_f64() {
            initial.insert(name, ms.max(0.) + 1.);
        }
    }
    Ok(Settings {
        selection,
        actor,
        targets,
        step_ms,
        update_steps,
        seed: o["seed"].as_u64().unwrap_or(20261220) as u32,
        critical_chance: o["criticalChance"].as_f64().unwrap_or(0.),
        initial,
    })
}
