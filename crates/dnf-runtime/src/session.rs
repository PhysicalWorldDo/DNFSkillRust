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
    /// The actor's position and facing before the first input or movement.
    pub fn initial_pose(&self) -> Pose {
        self.initial.actor.pose
    }
    pub fn media(&self) -> &Arc<Media> {
        &self.media
    }
    /// Per-hit percentage and count shown in the female infighter's skill
    /// window. A part names a source damage key such as `attack2`. Inspecting
    /// another variant leaves the selection and active cast untouched.
    pub fn infighter_panel_attack(
        &self,
        key: SkillKey,
        variant: u32,
        part: &str,
    ) -> Option<(i64, u32)> {
        let request = self.request(key, variant)?;
        dnf_skills::profile::infighter_panel_attack(&self.world, request, part)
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
            level: if (key.job, key.branch) == (14, 5) && s.kind == SkillKind::Active {
                *self.world.actor().passives.get(&key.id)?
            } else {
                s.level
            },
            linked: false,
            finish: false,
        })
    }
    pub fn select(&mut self, key: SkillKey, variant: u32) -> bool {
        self.request(key, variant)
            .is_some_and(|r| self.world.select(r))
    }
    pub fn press_skill(&mut self, key: SkillKey, variant: u32) -> bool {
        if !registered(key).is_some_and(|s| s.kind == SkillKind::Active) {
            return false;
        }
        let Some(request) = self.request(key, variant) else { return false; };
        // A parallel Chaser launch must not take over the active weapon's
        // repeat shortcut (in particular, Punto Wave's early finisher).
        let preserve = key == SkillKey::new(3, 3, 320) && self.world.active().is_some();
        let before = self.world.selection();
        let accepted = self.world.press_skill(request);
        if preserve && accepted {
            self.world.select(before);
        }
        accepted
    }
    /// Replace the equipped variants without restarting a cast or its timers.
    pub fn configure_variants(
        &mut self,
        bindings: impl IntoIterator<Item = (SkillKey, u32)>,
    ) -> Result<(), SessionError> {
        let mut choices = BTreeMap::new();
        for (key, variant) in bindings {
            if key.profession() != self.scene.key.profession()
                || !self.world.actor().variants.contains_key(&key.id)
                || self.request(key, variant).is_none()
            {
                return Err(SessionError::Option("variants"));
            }
            choices.insert(key.id, variant);
        }
        self.world.configure_variants(&choices);
        Ok(())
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
        // Arc Discharge is demonstrated with three real bar presses.
        if self.scene.key == SkillKey::new(2, 5, 400) {
            let id = match row.key.as_str() {
                "lead" => 374,
                "host" => 367,
                "follow" => 400,
                _ => return None,
            };
            return self.request(self.scene.key.profession().skill(id), 0);
        }
        if !matches!(row.key.as_str(), "lead" | "follow") {
            return None;
        }
        let key = self.scene.key;
        let variant = self.scene.variant();
        // A released trial uses two actual shortcuts in one world. The
        // first cast, costs, gauge and refusal rules run normally. The
        // follower chooses its route only when its own button goes down.
        if let (14, 5, 297 | 298 | 300..=305 | 307..=309 | 311..=313) =
            (key.job, key.branch, key.id)
        {
            return if row.key == "lead" {
                self.request(key.profession().skill(315), 0)
            } else {
                self.request(key, variant)
            };
        }
        // Each command requires a live summon, not a particular preceding
        // cast. The guided demonstrations perform the real summon first.
        if let (3, 2, 312 | 314) = (key.job, key.branch, key.id) {
            return if row.key == "lead" {
                self.request(key.profession().skill(if key.id == 312 { 310 } else { 96 }), 0)
            } else {
                self.request(key, variant)
            };
        }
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

fn infighter_intensions(actor: &mut Actor, scene: &Scenario) -> Result<(), SessionError> {
    let o = &scene.options;
    let (one, slots) = (&o["intension"], &o["intensions"]);
    if one.is_null() && slots.is_null() {
        if o["prepared"] == false {
            actor.intensions.clear();
        }
        return Ok(());
    }

    // Both forms replace the trial preset. The original single-skill
    // option can still be set to zero for a fully unboosted control.
    let invalid = if slots.is_null() {
        "intension"
    } else {
        "intensions"
    };
    actor.intensions = if slots.is_null() {
        let value = one
            .as_u64()
            .and_then(|n| u32::try_from(n).ok())
            .ok_or(SessionError::Option(invalid))?;
        if value == 0 {
            BTreeMap::new()
        } else {
            [(scene.key.id, value)].into()
        }
    } else {
        if !one.is_null() || !slots.as_object().is_some_and(|map| map.len() <= 3) {
            return Err(SessionError::Option(invalid));
        }
        serde_json::from_value(slots.clone()).map_err(|_| SessionError::Option(invalid))?
    };
    for (&id, &column) in &actor.intensions {
        let Some(owner) = registered(scene.key.profession().skill(id)) else {
            return Err(SessionError::Option(invalid));
        };
        let count = owner.manifest["intensions"].as_array().map_or(0, Vec::len);
        if column == 0 || column as usize > count {
            return Err(SessionError::Option(invalid));
        }
    }
    Ok(())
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
    let level = match o.get("level") {
        None | Some(Value::Null) => s.level,
        Some(value) => value
            .as_u64()
            .and_then(|level| u32::try_from(level).ok())
            .ok_or(SessionError::Option("level"))?,
    };
    let mut selection = Request {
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
                v.as_u64()
                    .and_then(|level| u32::try_from(level).ok())
                    .ok_or(SessionError::Option("passives"))?,
            );
        }
    }
    // The 7142 client reports resident rank 56 while its skill window
    // shows 57 (56 + 1) for Screw Straight. Apply the equipped rank once
    // to both the selection and shortcuts. Explicit ranks are final.
    if (k.job, k.branch) == (14, 5)
        && o["prepared"] != false
        && actor.weapon == p.weapon
        && let Some(screw) = registered(k.profession().skill(290))
    {
        let rank = actor.passives.entry(290).or_insert(screw.level + 1);
        if k.id == 290 && o["level"].is_null() {
            selection.level = *rank;
        }
    }
    prepare_actor(&mut actor, selection);
    if (k.job, k.branch) == (14, 5) && !o["variants"].is_null() {
        let choices: BTreeMap<u32, u32> = serde_json::from_value(o["variants"].clone())
            .map_err(|_| SessionError::Option("variants"))?;
        for (id, choice) in choices {
            let Some(equipped) = actor.variants.get_mut(&id) else {
                return Err(SessionError::Option("variants"));
            };
            let owner =
                registered(k.profession().skill(id)).ok_or(SessionError::Option("variants"))?;
            if choice as usize >= owner.controls().tags.len() {
                return Err(SessionError::Option("variants"));
            }
            if k.id != id {
                *equipped = choice;
            }
        }
    }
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
        let skasa = t["body"] == "skasaTraining";
        let goblin = t["body"] == "mechanicalGoblin";
        let nugol = t["body"] == "kingNugol";
        let balrog = t["body"] == "balrog";
        let calibrated = match &t["calibration"] {
            Value::Null => false,
            Value::String(value)
                if value == "cn7142"
                    && skasa
                    && !o["stats"].is_object()
                    && t["defence"].is_null() =>
            {
                true
            }
            _ => return Err(SessionError::Option("calibration")),
        };
        let training = skasa || goblin || nugol || balrog;
        let default_mode = if training { "lock" } else { "bag" };
        let mut target = Target::new(id, at, hp, t["mode"].as_str().unwrap_or(default_mode).into());
        if let Some(d) = t["defence"].as_f64() {
            if !(0.0..=1.).contains(&d) {
                return Err(SessionError::Option("defence"));
            }
            target.defence = Some(d as f32);
        }
        target.evasion = t["evasion"].as_f64().unwrap_or(0.).clamp(0., 1.);
        target.control_immune = t["controlImmune"].as_bool().unwrap_or(false);
        if training {
            if (k.job, k.branch) != (14, 5) {
                return Err(SessionError::Option("body"));
            }
            if skasa {
                target.set_skasa_training(calibrated);
            } else {
                if t["dir"].is_null() {
                    target.pose.dir = -pose.dir;
                    target.previous.dir = -pose.dir;
                }
                if nugol {
                    target.set_king_nugol();
                } else if balrog {
                    target.set_balrog();
                } else {
                    target.set_mechanical_goblin();
                }
            }
        }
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
    if (k.job, k.branch) == (14, 5) {
        infighter_intensions(&mut actor, scene)?;
    } else if let Some(n @ 0..=2) = o["intension"].as_u64() {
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
    let critical_chance = o["criticalChance"]
        .as_f64()
        .unwrap_or_else(|| dnf_skills::profile::critical_chance(&actor, k));
    Ok(Settings {
        selection,
        actor,
        targets,
        step_ms,
        update_steps,
        seed: o["seed"].as_u64().unwrap_or(20261220) as u32,
        critical_chance,
        initial,
    })
}
