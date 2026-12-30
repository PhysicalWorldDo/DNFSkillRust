//! One qualified entry point. A rule is chosen only after both the catalog and
//! the current actor have accepted its full job, branch and skill identity.
use crate::{
    common::cost::cost,
    fighter::striker,
    live,
    profile::*,
    swordman::{asura, berserker, shared, soulbringer, swordghost, weaponmaster},
};
use dnf_catalog::{SkillKey, SkillKind, SkillRecord, six_profession_catalog};
use dnf_sim::{
    rule::*,
    world::{Track, World},
};

pub struct Registry;
pub static REGISTRY: Registry = Registry;

type Factory = fn(&World, Request) -> Result<Vec<Stage>, &'static str>;

fn legacy_factory(k: SkillKey) -> Option<Factory> {
    Some(match (k.job, k.branch) {
        (0, 1) => weaponmaster::plan,
        (0, 2) if soulbringer::supports(k.id) => soulbringer::plan,
        (0, 3) if berserker::supports(k.id) => berserker::plan,
        (0, 4) if asura::supports(k.id) => asura::plan,
        (0, 5) if swordghost::supports(k.id) => swordghost::plan,
        (0, 2..=5) => shared::practice::plan,
        (1, 2) => striker::plan,
        _ => return None,
    })
}

/// Session entry, including passive demonstrations and contextual inputs.
/// A registered trial may still reject a cast in an unsuitable combat state.
pub fn registered(key: SkillKey) -> Option<&'static SkillRecord> {
    let s = six_profession_catalog().find(key)?;
    supports(s, s.controls().selected).then_some(s)
}

pub fn available(key: SkillKey, variant: u32) -> bool {
    six_profession_catalog()
        .find(key)
        .is_some_and(|s| supports(s, variant))
}

/// Shared by legacy input selection and the cast gate. Individual skills
/// still check their stance, prerequisites and cancel window.
pub fn supports_air(key: SkillKey) -> bool {
    matches!(
        (key.job, key.branch, key.id),
        (0, _, 16 | 17 | 49 | 107 | 108 | 258)
            | (0, 2, 60 | 264)
            | (1, 1 | 2, 17 | 58)
            | (1, 1, 110)
    )
}

fn supports(s: &SkillRecord, variant: u32) -> bool {
    if variant as usize >= s.controls().tags.len() {
        return false;
    }
    if s.is_legacy() {
        legacy_factory(s.key()).is_some()
    } else {
        live::route(s, variant).is_ok()
    }
}

pub fn linked(w: &World, id: u32, variant: Option<u32>) -> Option<Request> {
    let key = w.selection().key.profession().skill(id);
    if !legacy(key.profession()) {
        return None;
    }
    let s = six_profession_catalog().find(key)?;
    Some(Request {
        key,
        level: learned(w, id)
            .max(1)
            .max(if learned(w, id) == 0 { s.level } else { 0 }),
        variant: variant.unwrap_or(s.controls().selected),
        linked: true,
        finish: false,
    })
}

fn prep(w: &World, stage: Stage) -> InputAction {
    let mut r = w.selection();
    r.key.id = 0;
    let mut plan = Plan::new(r, "准备", 1., vec![stage]);
    plan.free = true;
    InputAction::Play(plan)
}
impl Rules for Registry {
    fn training_defaults(&self, key: SkillKey) -> bool {
        legacy(key.profession())
    }
    fn leave_idle(&self, w: &World, first: &Track) -> Vec<Command> {
        let k = first.request().key;
        if (k.job, k.branch) == (0, 5) && w.targets().is_empty() {
            return swordghost::leave_idle(w, first);
        }
        vec![]
    }
    fn base_speed(&self, r: Request) -> f64 {
        six_profession_catalog()
            .find(r.key)
            .map_or(0., |s| s.controls().speed)
    }
    fn walk_speed(&self, w: &World) -> f64 {
        let key = w.selection().key;
        if (key.job, key.branch) == (3, 3) && (key.id == 416 || w.has("practicalShift")) {
            return 143. * if w.has("practicalShift") { 1.719 } else { 1.639 };
        }
        if (key.job, key.branch) == (2, 5) {
            if w.has("walkerRide") {
                return 143. * (1.934 + 0.2 * w.var("walkerVP"));
            }
            if w.has("walkerDetonation") {
                return 143. * 1.684;
            }
        }
        if (key.job, key.branch) == (2, 2) {
            // The Launcher walks at 127.7% and runs at twice that speed.
            let walk = 143. * 1.277;
            return if w.actor().gait == dnf_sim::world::Gait::Run {
                walk * 2. / 1.6
            } else {
                walk
            };
        }
        if w.selection().key == SkillKey::new(1, 2, 84) {
            return if w.actor().gait == dnf_sim::world::Gait::Run {
                286. * 1.699 / 1.6
            } else {
                143. * 1.699
            };
        }
        if w.has("whiteTiger") || w.selection().key == SkillKey::new(1, 1, 84) {
            // World applies the generic run multiplier after this callback.
            return if w.actor().gait == dnf_sim::world::Gait::Run {
                286. * 1.668 / 1.6
            } else {
                143. * 1.668
            };
        }
        let bonus = w.buffs().get("hellbenter").map_or(0., |b| {
            let r = b.origin.request;
            row(record(r.key), r.level, 9) / 1000.
        });
        let swift_flame = if w.has("fireSpeed") {
            w.var("fireTravel")
        } else {
            0.
        };
        if (key.job, key.branch) == (14, 5) {
            let walk = live::infighter::passive::walk_speed(w);
            return if w.actor().gait == dnf_sim::world::Gait::Run {
                walk * 2. / 1.6
            } else {
                walk
            };
        }
        225. * (1. + bonus + swift_flame)
    }
    fn damage_stats(&self, w: &World, r: Request) -> dnf_sim::damage::TrialStats {
        let mut stats = w.actor().stats;
        if (r.key.job, r.key.branch) == (14, 5) {
            let factor = live::infighter::passive::modifiers(w).physical_factor as f32;
            stats.base *= factor;
            stats.physical *= factor;
        }
        if (r.key.job, r.key.branch) == (0, 1)
            && let Some(buff) = w.buffs().get("khazan")
            && buff.origin.request.key == SkillKey::new(0, 1, 25)
        {
            stats.strength += weaponmaster::s025_khazan::strength(w, buff.origin);
        }
        stats
    }
    fn accuracy_bonus(&self, w: &World, r: Request) -> f64 {
        if (r.key.job, r.key.branch) == (14, 5) {
            live::infighter::passive::accuracy(w)
        } else {
            0.
        }
    }
    fn after_damage(&self, w: &World, r: Request, out: &mut Vec<Command>) {
        if (r.key.job, r.key.branch) == (14, 5) {
            live::infighter::tension::hit(w, r, out);
        }
    }
    fn status_before_damage(&self, w: &World, t: &Track, i: usize) -> Option<(&'static str, f64)> {
        if t.request().key != SkillKey::new(0, 2, 5) {
            return None;
        }
        shared::status::bremen_before_damage(w, t, i)
    }
    fn damage_input(
        &self,
        w: &World,
        r: Request,
        key: &str,
        bonus: f64,
    ) -> Option<dnf_sim::damage::DamageInput> {
        self.damage_input_from(w, r, key, bonus, None)
    }
    fn damage_input_from(
        &self,
        w: &World,
        r: Request,
        key: &str,
        bonus: f64,
        object: Option<u32>,
    ) -> Option<dnf_sim::damage::DamageInput> {
        crate::common::damage::resolve(w, r, key, bonus, object)
    }
    fn prepare(&self, w: &World, mut r: Request) -> Result<Plan, &'static str> {
        if r.key.profession() != w.selection().key.profession() {
            return Err("profession");
        }
        // Resolve new registrations before legacy redirects, including 452,
        // passive demonstrations, movement shortcuts and weapon-dependent costs.
        if !legacy(r.key.profession()) {
            let s = six_profession_catalog().find(r.key).ok_or("unknown")?;
            return live::prepare(w, r, s);
        }
        let original = registered(r.key).ok_or("unknown")?;
        if r.variant as usize >= original.controls().tags.len() {
            return Err("variant");
        }
        let mut next = None;
        if r.key.id == 452 {
            let (req, i) = crate::chain::next(w).ok_or("chain")?;
            r = req;
            next = Some(i);
        }
        if original.kind == SkillKind::Passive {
            let id = original
                .controls()
                .demonstration(r.variant)
                .ok_or("passive")?;
            let demo_variant = match (r.key.job, r.key.branch, id) {
                (0, 1, 49) => Some(0),
                (0, 1, 245) => Some(1),
                _ => None,
            };
            r = linked(w, id, demo_variant).ok_or("missingLink")?;
        }
        if (r.key.job, r.key.branch, r.key.id) == (0, 3, 85) && w.flag("bloodSwordArmed") {
            r.finish = true;
        }
        if (r.key.job, r.key.branch, r.key.id, r.variant) == (0, 5, 302, 1)
            && w.timer("dance").is_some()
        {
            r.finish = true;
        }
        let s = record(r.key);
        if r.level == 0 || r.level > s.maximum {
            return Err("level");
        }
        // In 7142 the second press removes the aura without entering 142.
        // Keep the normal admission, resource and cooldown checks.
        if r.key == SkillKey::new(0, 3, 76) && w.has("frenzy") {
            let mut plan = Plan::new(r, &s.name, rate(w, r.key), vec![]);
            plan.cost = cost(w, r);
            plan.autonomous.push(Command::RemoveBuff("frenzy"));
            return Ok(plan);
        }
        let stages = legacy_factory(r.key).ok_or("profession")?(w, r)?;
        let mut plan = Plan::new(r, &s.name, rate(w, r.key), stages);
        if let Some(next) = next {
            plan.stages[0].cues.extend([
                (When::Enter, Command::Set("chainIndex", next as f64)),
                (When::Enter, Command::Set("chainLast", w.now())),
            ]);
        }
        plan.cost = cost(w, r);
        if (r.key.job, r.key.id) == (0, 17) {
            shared::air::configure(w, &mut plan);
        }
        if (r.key.job, r.key.branch) == (1, 2) {
            striker::setup(w, r, &mut plan);
        }
        if (r.key.job, r.key.branch) == (0, 1) {
            weaponmaster::configure(w, &mut plan);
        }
        plan.weapon_pause = weapon_pause(&w.actor().weapon);
        plan.air = supports_air(r.key);
        plan.keep_facing = r.key.job == 0 && matches!(r.key.id, 81 | 103);
        plan.interrupt |= w.active().is_some_and(|t| {
            // 7142 accepts Ground Wave during Asura's first normal swing
            // (action 8), even though the skill lists only stand and dash.
            if (r.key.job, r.key.branch, r.key.id) == (0, 4, 20)
                && t.stage.name == "basic"
                && t.stage.motion == "attack1"
            {
                return true;
            }
            if (r.key.job, r.key.branch) == (0, 1)
                && (weaponmaster::cancel(t, r.key.id)
                    || t.skill() == 258
                        && t.variant() == 1
                        && t.index == 2
                        && w.objects()
                            .iter()
                            .any(|o| o.track.origin.cast == t.origin.cast && o.track.count > 0))
            {
                return true;
            }
            if (r.key.job, r.key.branch) == (0, 5)
                && t.skill() != r.key.id
                && matches!(t.skill(), 284 | 287 | 294 | 298 | 301 | 293)
                && matches!(r.key.id, 291 | 293 | 297 | 299 | 303 | 337 | 344)
            {
                return true;
            }
            if (r.key.job, r.key.branch, r.key.id) == (0, 5, 283)
                && t.variant() == 1
                && matches!(t.skill(), 292 | 293 | 295)
                && t.count > 0
            {
                return true;
            }
            if (r.key.job, r.key.branch, t.skill()) == (0, 4, 62)
                && w.timer("rift").is_some()
                && (r.key.id == 74 && !w.flag("pvp")
                    || t.variant() == 1 && matches!(r.key.id, 21 | 22))
            {
                return true;
            }
            if (r.key.job, r.key.branch, r.key.id) == (0, 4, 57)
                && t.skill() == 234
                && t.variant() == 2
                && t.value("sent") > 0.
            {
                return true;
            }
            if (r.key.job, r.key.branch) == (0, 2)
                && ((t.skill() == 60
                    && t.variant() == 2
                    && t.index == 1
                    && t.frame >= 5
                    && matches!(r.key.id, 5 | 263 | 96 | 342))
                    || (t.skill() == 96 && t.variant() == 2 && t.frame >= 3))
            {
                return true;
            }
            t.skill() == 0 && (plan.air || matches!(r.key.id, 11 | 190))
                || r.key.id == 11 && t.stage.motion == "dashAttack"
                || t.stage.name == "basic"
                    && s.manifest["states"]
                        .as_array()
                        .is_some_and(|v| v.iter().any(|v| v == "[attack]"))
        });
        Ok(plan)
    }
    fn input(&self, w: &World, key: &str) -> Option<InputAction> {
        let r = w.selection();
        if (r.key.job, r.key.branch) == (2, 5) && w.has("walkerRide") && matches!(key, "X" | "jump") {
            return live::assault::walker::input(w, key);
        }
        if !legacy(r.key.profession()) {
            if (r.key.job, r.key.branch) == (14, 5)
                && let Some(action) = live::infighter::basic::input(w, key)
            {
                return Some(action);
            }
            if (r.key.job, r.key.branch, key) == (14, 5, "A")
                && let Some(action) = live::infighter::input(w)
            {
                return Some(action);
            }
            if (r.key.job, r.key.branch, r.key.id, key) == (3, 3, 320, "linked") {
                let (primary, variant, _) = live::route(registered(r.key)?, r.variant).ok()?;
                return Some(InputAction::Cast(Request {
                    key: primary.key(), level: primary.level, variant, ..r
                }));
            }
            if matches!((r.key.job, r.key.branch, r.key.id, key), (3, 3, 66 | 68 | 112 | 117 | 127 | 304 | 320 | 321 | 396..=398 | 416, "X"))
                && let Some(action) = live::battlemage::attack(w)
            {
                return Some(action);
            }
            if (r.key.job,r.key.branch,key)==(2,5,"X")
                && let Some(action)=live::assault::pistol(w){
                return Some(action);
            }
            if (r.key.job, r.key.branch, key) == (2, 4, "X")
                && let Some(action) = live::spitfire::musket(w)
            {
                return Some(action);
            }
            if matches!((r.key.job,r.key.branch,r.key.id,key),(3,1|2|4|5,15,"jump") | (3,3,416,"jump") | (3,4,87,"jump"))
                && w.active().is_none() && w.actor().pose.z==0. {
                return Some(live::elementalist::lantern::jump(r));
            }
            if matches!((r.key.job, r.key.branch, r.key.id, key), (2, 3, 120, "jump") | (2, 5, 371, "jump"))
                && w.active().is_none()
                && w.actor().pose.z == 0.
            {
                return Some(live::mechanic::special_force::jump(r));
            }
            if (r.key.job, r.key.branch, key) == (2, 3, "X")
                && let Some(action) = live::mechanic::pistol(w)
            {
                return Some(action);
            }
            if (r.key.job, r.key.branch) == (2, 2)
                && let Some(action) = live::launcher::input(w, key)
            {
                return Some(action);
            }
            if matches!((r.key.job, r.key.branch, r.key.id), (2, 1, _) | (2, 2, 3))
                && let Some(action) = live::ranger::input(w, key)
            {
                return Some(action);
            }
            if let Some(action) = live::nenmaster::input(w, key) {
                return Some(action);
            }
            if (r.key.job, r.key.branch, key) == (1, 3, "X")
                && let Some(action) = live::brawler::attack(w)
            {
                return Some(action);
            }
            if (r.key.job, r.key.branch, key) == (1, 4, "X")
                && let Some(action) = live::grappler::attack(w)
            {
                return Some(action);
            }
            return match key {
                "X" | "jump" | "linked" => Some(InputAction::Refuse("unverifiedInput")),
                _ => None,
            };
        }
        if r.key.job == 0
            && (key == "X" || key == "A" && r.key.id == 17)
            && let Some(action) = shared::air::attack(w)
        {
            return Some(action);
        }
        if (r.key.job, r.key.branch) == (1, 2)
            && let Some(a) = striker::input(w, key)
        {
            return Some(a);
        }
        if (r.key.job, r.key.branch) == (0, 1)
            && let Some(action) = weaponmaster::input(w, key)
        {
            return Some(action);
        }
        if (r.key.job, r.key.branch) == (0, 5)
            && let Some(action) = swordghost::input(w, key)
        {
            return Some(action);
        }
        if (r.key.job, r.key.branch) == (0, 4)
            && let Some(action) = asura::input(w, key)
        {
            return Some(action);
        }
        if (r.key.job, r.key.branch) == (0, 2)
            && let Some(action) = soulbringer::input(w, key)
        {
            return Some(action);
        }
        if r.key.job == 0
            && let Some(action) = shared::escape::input(w, key)
        {
            return Some(action);
        }
        match key {
            "jump" if r.key.job == 0 => Some(prep(w, shared::air::jump(w))),
            "linked" if r.key.job == 0 && r.key.id == 11 => {
                let wm = r.key.branch == 1;
                let mut stage = Stage::new("dashAttack").dx(80.).named("冲刺");
                if wm {
                    stage = stage
                        .rate(w.actor().speed / 100.)
                        .enter(Command::Voice("SM_THRUST".into()));
                }
                Some(prep(w, stage))
            }
            "X" if r.key.id == 11 && w.active().is_some_and(|a| a.skill() == 0) => {
                Some(InputAction::Cast(r))
            }
            "linked" if r.key.id == 190 => {
                let mut stage = Stage::new("down").named("倒地").ms(1500.);
                if r.key.job == 0 && r.key.branch == 1 {
                    stage = stage
                        .enter(Command::Hp(-100))
                        .enter(Command::Voice("R_SM_DMG".into()));
                }
                Some(prep(w, stage))
            }
            "linked" => record(r.key)
                .controls()
                .linked(r.variant)
                .and_then(|id| linked(w, id, None))
                .map(InputAction::Cast),
            "X" if r.key.job == 0 => Some(shared::basic::plan(w)),
            "X" if (r.key.job, r.key.branch) == (1, 2) => {
                let i = w.combo() % 4 + 1;
                let mut req = r;
                req.key.id = 174;
                let stage = Stage::new(format!("attack{i}"))
                    .hit(format!("attackInfo{i}"), "attack")
                    .whole();
                let mut plan = Plan::new(req, "basic", w.actor().speed / 100., vec![stage]);
                plan.basic = true;
                plan.free = true;
                plan.weapon_pause = weapon_pause(&w.actor().weapon);
                Some(InputAction::Play(plan))
            }
            _ => None,
        }
    }
    fn init(&self, w: &World) -> Vec<Command> {
        let k = w.selection().key;
        if (k.job, k.branch) == (14, 5) {
            return live::infighter::init(w);
        }
        if (k.job, k.branch) == (1, 2) {
            return striker::init(w);
        }
        if k.job != 0 || w.flag("unprepared") {
            return vec![];
        }
        let mut out = vec![];
        let buffs: &[(u32, &str)] = match k.branch {
            2 => &[(18, "keiga"), (82, "kalla")],
            3 => &[(76, "frenzy"), (40, "derange"), (90, "memory")],
            4 => return asura::init(w),
            5 => &[(290, "binity")],
            _ => &[],
        };
        for &(id, name) in buffs {
            if k.id == id
                || k.id == 10 && id == 76
                || learned(w, id) == 0
                || id == 90 && k.id == 63
                || id == 53 && k.id == 52
            {
                continue;
            }
            out.push(Command::Buff(name, -1.));
        }
        out
    }
    fn tick(&self, w: &World, _dt: f64, out: &mut Vec<Command>) {
        let k = w.selection().key;
        if (k.job, k.branch) == (14, 5) {
            live::infighter::tension::tick(w, out);
            return;
        }
        if (k.job, k.branch) == (3, 3) {
            live::battlemage::tick(w,out);
            return;
        }
        if !legacy(k.profession()) {
            return;
        }
        if (k.job, k.branch) == (1, 2) {
            striker::tick(w, out);
            return;
        }
        shared::status::tick(w, out);
        if (w.selection().key.job, w.selection().key.branch) == (0, 4) {
            asura::tick(w, out);
        }
        if (k.job, k.branch) == (0, 2) {
            soulbringer::tick(w, out);
        }
        if (k.job, k.branch) == (0, 3) {
            crate::swordman::berserker::buffs::tick(w, out);
        }
    }
    fn buff_on_contact(
        &self,
        w: &World,
        t: &Track,
        i: usize,
    ) -> Option<(&'static str, Vec<Command>)> {
        let key = t.request().key;
        if (key.job, key.branch) == (3, 2) {
            return live::summoner::moonshade::infection(w, t, i);
        }
        None
    }
    fn event(&self, w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
        let k = t.request().key;
        if !legacy(k.profession()) {
            live::event(w, t, s, out);
            return;
        }
        if (k.job, k.branch) == (1, 2) {
            striker::event(w, t, s, out);
            return;
        }
        if t.request().key.job == 0 {
            if let Signal::Frame(f) = s {
                shared::layers::frame(w, t, f, out);
            }
            if let Signal::Contact(i) = s {
                shared::status::contact(w, t, i, out);
            }
            if t.skill() == 174 {
                shared::basic::event(w, t, s, out);
            }
            shared::practice::event(w, t, s, out);
            if t.request().key.branch == 1 {
                weaponmaster::event(w, t, s, out);
            }
            if t.request().key.branch == 2 {
                soulbringer::event(w, t, s, out);
            }
            if t.request().key.branch == 5 {
                swordghost::event(w, t, s, out);
            }
            if t.request().key.branch == 4 {
                asura::event(w, t, s, out);
            }
            if t.request().key.branch == 3 {
                crate::swordman::berserker::event(w, t, s, out);
            }
        }
    }
    fn after_hurt(&self, w: &World, out: &mut Vec<Command>) {
        let key = w.selection().key;
        if (key.job, key.branch) == (14, 5) {
            live::infighter::basic::escape::after_hurt(w, out);
        }
    }
    fn incoming(
        &self,
        w: &World,
        amount: i64,
        behind: bool,
        draw: f64,
        out: &mut Vec<Command>,
    ) -> i64 {
        let k = w.selection().key;
        if (k.job, k.branch) == (14, 5) && draw < live::infighter::passive::evasion(w) {
            return 0;
        }
        if (k.job, k.branch) == (2, 5) {
            return live::assault::fortress_guard(w, amount, out);
        }
        if (k.job, k.branch) == (3, 1) {
            return live::elementalist::curtain_guard(w, amount, out);
        }
        if (k.job, k.branch) == (3, 2) && w.has("moonshadeGuard") {
            return (amount as f64 * 0.85).round() as i64;
        }
        if !legacy(k.profession()) {
            return amount;
        }
        if (k.job, k.branch) == (1, 2) {
            return striker::incoming(w, amount, behind, out);
        }
        if (w.selection().key.job, w.selection().key.branch) == (0, 1) {
            return weaponmaster::incoming(w, amount, behind, out);
        }
        if w.selection().key.job == 0
            && w.selection().key.branch == 4
            && learned(w, 92) > 0
            && w.now() >= w.var("nextEye")
        {
            let eye = record(w.selection().key.profession().skill(92));
            out.push(Command::Set(
                "nextEye",
                w.now()
                    + (row(eye, learned(w, 92), 2)
                        * (1.
                            - if w.has("eyeWave") {
                                w.var("eyeReduction")
                            } else {
                                0.
                            }))
                    .round(),
            ));
            if draw < row(eye, learned(w, 92), 3) / 1000. {
                return 0;
            }
        }
        if w.has("retrace")
            || w.has("escape")
            || w.has("rebound")
            || w.has("barrier")
            || w.has("kallaGuard")
            || w.has("ghostGuard")
        {
            0
        } else if (w.selection().key.job, w.selection().key.branch) == (0, 3) {
            crate::swordman::berserker::buffs::guard(w, amount, out)
        } else {
            amount
        }
    }
}
