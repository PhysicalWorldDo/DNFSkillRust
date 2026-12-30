//! One deterministic world per practice session. Rules read the public view,
//! then submit typed commands. Only this module mutates combat state.
mod actor;
mod cast;
mod contact;
mod event;
mod flash;
mod input;
mod motion;
mod object;
mod target;
mod timer;
mod track;
pub use contact::attack_bounds;
mod command;
mod sound;
mod spectrum;
mod status;

use crate::{
    Pose, RandomDomains,
    control::collision_substeps,
    media::{Library, Motion},
    rule::*,
};
pub use actor::{Actor, Gait, edge, lane};
use dnf_core::SkillKey;
pub use event::{Event, EventKind};
use flash::{ScreenFlash, ScreenShake};
pub use spectrum::Afterimage;
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};
pub use target::{BAG_HULL, Target};
use track::{Cast, NEXT, RELEASED, STOP, SWUNG};
pub use track::{Draw, Object, Origin, Track};

#[derive(Debug, Clone)]
pub struct Settings {
    pub selection: Request,
    pub actor: Actor,
    pub targets: Vec<Target>,
    pub step_ms: f64,
    pub update_steps: Vec<f64>,
    pub seed: u32,
    pub critical_chance: f64,
    pub initial: BTreeMap<&'static str, f64>,
}
#[derive(Debug, Clone, Copy)]
pub struct Buff {
    pub origin: Origin,
    pub start: f64,
    pub until: f64,
}
/// Next paid cooldown and the number of outstanding uses, including
/// later charges waiting for this one. A usable shortcut may be recharging.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Recharge {
    pub pending: usize,
    pub remaining_ms: f64,
    pub period_ms: f64,
}
struct ShockStack {
    at: f64,
    until: f64,
    charges: u32,
}
struct Periodic {
    shocks: Vec<ShockStack>,
    origin: Origin,
    target: usize,
    key: &'static str,
    next: f64,
    interval: f64,
    until: f64,
}

pub struct World {
    seed: u32,
    library: Arc<dyn Library>,
    rules: &'static dyn Rules,
    selection: Request,
    now: f64,
    pending: f64,
    pending_damage: Vec<i64>,
    scheduled: Vec<(f64, Origin, Vec<Command>)>,
    step_ms: f64,
    updates: Vec<f64>,
    step: u64,
    slice: u64,
    dt: f64,
    next_update: f64,
    tick_origin: Pose,
    tick_end: f64,
    serial: u64,
    rng: RandomDomains,
    critical_chance: f64,
    actor: Actor,
    targets: Vec<Target>,
    shared_hits: BTreeMap<u64, BTreeSet<(u32, usize)>>,
    keys: BTreeSet<String>,
    last_tap: Option<(i32, f64)>,
    cooldowns: BTreeMap<u32, Vec<std::ops::Range<f64>>>,
    refreshed_through: u64,
    last_cast_starts: BTreeMap<u32, (f64, Pose)>,
    last_cast: Option<(Origin, f64, Option<&'static str>)>,
    buffs: BTreeMap<&'static str, Buff>,
    vars: BTreeMap<&'static str, f64>,
    effects: Vec<Draw>,
    flashes: Vec<ScreenFlash>,
    shakes: Vec<ScreenShake>,
    spectrum: spectrum::Trails,
    objects: Vec<Object>,
    active: Option<Cast>,
    timelines: Vec<Track>,
    periodic: Vec<Periodic>,
    programs: BTreeMap<(u64, String), u32>,
    sound_sequences: BTreeMap<String, u32>,
    events: Vec<Event>,
    chain: Option<(Vec<u32>, f64)>,
    combo: usize,
    last_basic: f64,
    basic_due: Option<f64>,
}

impl World {
    pub fn new(library: Arc<dyn Library>, rules: &'static dyn Rules, settings: Settings) -> Self {
        let mut world = Self {
            library,
            rules,
            selection: settings.selection,
            now: 0.,
            pending: 0.,
            pending_damage: Vec::new(),
            scheduled: vec![],
            step_ms: settings.step_ms,
            updates: settings.update_steps,
            step: 0,
            slice: 0,
            dt: settings.step_ms,
            next_update: settings.step_ms,
            tick_origin: settings.actor.pose,
            tick_end: 0.,
            serial: 0,
            seed: settings.seed,
            rng: RandomDomains::new(settings.seed),
            critical_chance: settings.critical_chance,
            actor: settings.actor,
            targets: settings.targets,
            shared_hits: BTreeMap::new(),
            keys: BTreeSet::new(),
            last_tap: None,
            cooldowns: BTreeMap::new(),
            refreshed_through: 0,
            last_cast_starts: BTreeMap::new(),
            last_cast: None,
            buffs: BTreeMap::new(),
            vars: settings.initial,
            effects: Vec::new(),
            flashes: Vec::new(),
            shakes: Vec::new(),
            spectrum: spectrum::Trails::default(),
            objects: Vec::new(),
            active: None,
            timelines: vec![],
            periodic: Vec::new(),
            programs: BTreeMap::new(),
            sound_sequences: BTreeMap::new(),
            events: Vec::new(),
            chain: None,
            combo: 0,
            last_basic: f64::NEG_INFINITY,
            basic_due: None,
        };
        let commands = rules.init(&world);
        world.apply_global(commands);
        world
    }
    pub fn seed(&self) -> u32 {
        self.seed
    }
    pub fn selection(&self) -> Request {
        self.selection
    }
    pub fn select(&mut self, r: Request) -> bool {
        if r.key.profession() != self.selection.key.profession() {
            return false;
        }
        // Keep temporary speed bonuses when the selected skill changes.
        self.actor.speed += self.rules.base_speed(r) - self.rules.base_speed(self.selection);
        if let Some(equipped) = self.actor.variants.get_mut(&r.key.id) {
            *equipped = r.variant;
        }
        self.selection = r;
        true
    }
    pub fn configure_variants(&mut self, choices: &BTreeMap<u32, u32>) {
        for (id, equipped) in &mut self.actor.variants {
            *equipped = choices.get(id).copied().unwrap_or_default();
        }
    }
    pub fn actor(&self) -> &Actor {
        &self.actor
    }
    pub fn unlimited_mp(&self) -> bool {
        self.flag("unlimitedMp")
    }
    pub fn unlimited_cubes(&self) -> bool {
        self.flag("unlimitedCubes")
    }
    pub fn has_mp(&self, cost: i64) -> bool {
        self.unlimited_mp() || self.actor.mp >= cost
    }
    pub fn targets(&self) -> &[Target] {
        &self.targets
    }
    pub fn active(&self) -> Option<&Track> {
        self.active.as_ref().map(|c| &c.track)
    }
    pub fn objects(&self) -> &[Object] {
        &self.objects
    }
    pub fn effects(&self) -> &[Draw] {
        &self.effects
    }
    pub fn events(&self) -> &[Event] {
        &self.events
    }
    pub fn take_events(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.events)
    }
    pub fn buffs(&self) -> &BTreeMap<&'static str, Buff> {
        &self.buffs
    }
    pub fn has(&self, k: &str) -> bool {
        self.buffs.contains_key(k)
    }
    pub fn var(&self, k: &str) -> f64 {
        self.vars.get(k).copied().unwrap_or(0.)
    }
    pub fn flag(&self, k: &str) -> bool {
        self.var(k) != 0.
    }
    pub fn held(&self, k: &str) -> bool {
        self.keys.contains(k)
    }
    pub fn x_axis(&self) -> i32 {
        self.held("right") as i32 - self.held("left") as i32
    }
    pub fn y_axis(&self) -> i32 {
        self.held("down") as i32 - self.held("up") as i32
    }
    pub fn now(&self) -> f64 {
        self.now
    }
    pub fn time(&self) -> f64 {
        self.now + self.pending
    }
    pub fn custom_steps(&self) -> bool {
        !self.updates.is_empty()
    }
    pub fn status_sample(&self) -> f64 {
        self.rng.status.clone().next_unit()
    }
    pub fn effect_sequence(&self) -> impl Iterator<Item = f64> + use<> {
        let mut rng = self.rng.effect.clone();
        std::iter::from_fn(move || Some(rng.next_unit()))
    }
    pub fn effect_samples<const N: usize>(&self) -> [f64; N] {
        let mut rng = self.rng.effect.clone();
        std::array::from_fn(|_| rng.next_unit())
    }
    pub fn dt(&self) -> f64 {
        self.dt
    }
    pub fn combo(&self) -> usize {
        self.combo
    }
    pub fn tick_origin(&self) -> Pose {
        self.tick_origin
    }
    pub fn tick_end(&self) -> f64 {
        self.tick_end
    }
    pub fn next_world_update(&self) -> f64 {
        self.next_update
    }
    pub fn base_step(&self) -> f64 {
        self.step_ms
    }
    pub fn library(&self) -> &dyn Library {
        self.library.as_ref()
    }
    pub fn configure_chain(&mut self, order: Vec<u32>, delay: f64) {
        if order.is_empty() {
            return;
        }
        self.chain = Some((order, delay));
        self.vars.remove("chainIndex");
        self.vars.remove("chainLast");
    }
    pub fn chain(&self) -> Option<(&[u32], f64)> {
        self.chain
            .as_ref()
            .map(|(ids, delay)| (ids.as_slice(), *delay))
    }
    /// A training reset also covers charges and casts that start their
    /// cooldown on exit. Later casts, even in this same tick, pay normally.
    pub fn refresh_cooldowns(&mut self) {
        self.cooldowns.clear();
        self.refreshed_through = self.serial;
        self.vars.remove("switchAt");
        self.vars.remove("shiftDue");
    }
    pub fn ready_at(&self, id: u32) -> Option<f64> {
        Some(self.cooldowns.get(&id)?.first()?.end)
    }
    /// Read the same schedule used for admission, after all modifiers. Do
    /// not advance it or estimate the duration from a later skill selection.
    pub fn recharge(&self, id: u32) -> Option<Recharge> {
        let mut unpaid = self.cooldowns.get(&id)?.iter().filter(|r| r.end > self.now);
        let next = unpaid.next()?;
        Some(Recharge {
            pending: 1 + unpaid.count(),
            remaining_ms: next.end - self.now,
            period_ms: next.end - next.start,
        })
    }
    /// Last successful Begin in this trial, independent of HUD event drains
    /// and cooldown resets. A new session starts with no cast history.
    pub fn last_cast_start(&self, id: u32) -> Option<f64> {
        self.last_cast_starts.get(&id).map(|&(time, _)| time)
    }
    /// Position and facing at the same Begin, before the first stage
    /// can dash or turn. Screen effects may outlive that stage or cast.
    pub fn last_cast_pose(&self, id: u32) -> Option<Pose> {
        self.last_cast_starts.get(&id).map(|&(_, pose)| pose)
    }
    /// Most recent paid cast and its termination, even after the HUD has
    /// drained the event queue. A late End from another cast cannot close it.
    pub fn last_cast(&self) -> Option<(Request, f64, Option<&'static str>)> {
        self.last_cast
            .map(|(origin, start, end)| (origin.request, start, end))
    }
    pub fn cooldown(&self, id: u32) -> f64 {
        self.ready_at(id).map_or(0., |t| (t - self.now).max(0.))
    }
    fn selected_origin(&self) -> Origin {
        Origin {
            request: self.selection,
            cast: 0,
            entity: 0,
        }
    }
    fn origin(&self) -> Origin {
        self.active()
            .map_or_else(|| self.selected_origin(), |a| a.origin)
    }
    fn next_id(&mut self) -> u64 {
        self.serial += 1;
        self.serial
    }
    fn emit(&mut self, origin: Origin, kind: EventKind) {
        self.emit_from(origin, 0, kind);
    }
    fn emit_from(&mut self, origin: Origin, parent: u64, kind: EventKind) {
        if matches!(kind, EventKind::Begin { .. }) {
            self.last_cast_starts
                .insert(origin.request.key.id, (self.now, self.actor.pose));
            self.last_cast = Some((origin, self.now, None));
        } else if let EventKind::End { reason } = &kind
            && let Some((previous, _, outcome)) = self.last_cast.as_mut()
            && previous.cast == origin.cast
            && previous.entity == origin.entity
        {
            *outcome = Some(*reason);
        }
        self.events.push(Event {
            time: self.now,
            cast: origin.cast,
            entity: origin.entity,
            parent,
            skill: origin.request.key,
            kind,
        });
    }
    fn media_key(&self, key: SkillKey) -> SkillKey {
        if key.id == 0 { self.selection.key } else { key }
    }
    pub fn advance(&mut self, ms: f64) {
        if !ms.is_finite() || ms < 0. {
            return;
        }
        self.pending += ms;
        loop {
            let dt = self
                .updates
                .get(self.step as usize)
                .copied()
                .unwrap_or(self.step_ms);
            if self.pending + 1e-8 < dt || dt <= 0. {
                break;
            }
            self.pending = (self.pending - dt).max(0.);
            let end = self.now + dt;
            self.tick_origin = self.actor.pose;
            self.tick_end = self.active().map_or(0., |t| t.elapsed + dt);
            self.next_update = end
                + self
                    .updates
                    .get(self.step as usize + 1)
                    .copied()
                    .unwrap_or(self.step_ms);
            self.sample_spectrum(end);
            let interval = self.active().map(|a| a.stage.contact_interval).or_else(|| {
                self.objects
                    .iter()
                    .map(|o| &o.track.stage)
                    .chain(self.timelines.iter().map(|t| &t.stage))
                    .filter(|stage| stage.substep_while_idle && stage.contact_interval > 0.)
                    .map(|stage| stage.contact_interval)
                    .min_by(f64::total_cmp)
            });
            for part in collision_substeps(dt, interval) {
                self.dt = part;
                self.update();
            }
            self.step += 1;
            self.now = if self.updates.is_empty() {
                self.step as f64 * self.step_ms
            } else {
                end
            };
            self.dt = self
                .updates
                .get(self.step as usize)
                .copied()
                .unwrap_or(self.step_ms);
        }
    }
    fn update(&mut self) {
        self.slice += 1;
        self.now += self.dt;
        self.flashes.retain(|flash| self.now < flash.end());
        self.shakes.retain(|shake| shake.active_until(self.now));
        self.actor.previous = self.actor.pose;
        self.update_status();
        for t in &mut self.targets {
            t.update(self.now, self.dt);
        }
        self.update_effects();
        self.update_objects();
        if let Some(c) = self.active.take() {
            self.update_cast(c);
        } else if self.actor.hp > 0 {
            let (x, y) = (self.x_axis(), self.y_axis());
            self.update_gait(false);
            if self.actor.gait.moving() {
                let pace = if self.actor.gait == Gait::Run {
                    1.6
                } else {
                    1.
                };
                let dist = self.rules.walk_speed(self) * pace * self.dt / 1000.;
                let p = &mut self.actor.pose;
                if x != 0 {
                    p.dir = x;
                }
                p.x = edge(p.x + x as f64 * dist);
                p.y = lane(p.y + y as f64 * 0.65 * dist);
            }
        }
        if self.basic_due.is_some_and(|at| self.now >= at) {
            self.basic_due = None;
            if self.actor.hp > 0 && self.active.is_none() && self.held("X") {
                self.basic();
            }
        }
        if !self.scheduled.is_empty() {
            for (when, origin, ops) in std::mem::take(&mut self.scheduled) {
                if self.now >= when {
                    for op in ops {
                        self.apply_as(origin, None, op);
                    }
                } else {
                    self.scheduled.push((when, origin, ops));
                }
            }
        }
        for amount in std::mem::take(&mut self.pending_damage) {
            self.incoming(amount, true, false);
        }
        let mut commands = Vec::new();
        self.rules.tick(self, self.dt, &mut commands);
        self.apply_global(commands);
        self.update_timers();
        // A delayed wave can outlive the actor and overlap another cast.
        if !self.shared_hits.is_empty() {
            self.shared_hits.retain(|&cast, _| {
                self.active
                    .as_ref()
                    .is_some_and(|c| c.track.origin.cast == cast)
                    || self.objects.iter().any(|o| o.track.origin.cast == cast)
                    || self.timelines.iter().any(|t| t.origin.cast == cast)
                    || self.scheduled.iter().any(|(_, o, _)| o.cast == cast)
            });
        }
    }
}
