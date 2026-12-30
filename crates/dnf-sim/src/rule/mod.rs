//! Read-only decisions supplied by a profession. The world owns the mutable state.
mod spec;
pub use spec::*;

use crate::world::{Track, World};
use dnf_core::SkillKey;

#[derive(Clone, Copy, Debug)]
pub struct Request {
    pub key: SkillKey,
    pub variant: u32,
    pub level: u32,
    pub linked: bool,
    pub finish: bool,
}

pub enum InputAction {
    Cast(Request),
    Play(Plan),
    Incoming(i64),
    Refuse(&'static str),
    Ignore,
    Cancel,
    Interrupt(&'static str),
    Apply(Vec<Command>),
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Signal<'a> {
    Enter,
    Frame(i32),
    Travel,
    /// World time before the object clock advances, including frozen updates.
    Clock,
    Trigger(&'static str),
    Update,
    Contact(usize),
    Block,
    Exit,
    Interrupt,
    Button(&'a str),
}

pub trait Rules: Send + Sync {
    /// Compatibility for training scenarios that rely on an implicit hit
    /// volume and minimum damage. Observed casts must opt out of both.
    fn training_defaults(&self, _key: SkillKey) -> bool {
        true
    }
    fn prepare(&self, world: &World, request: Request) -> Result<Plan, &'static str>;
    fn input(&self, _world: &World, _key: &str) -> Option<InputAction> {
        None
    }
    fn init(&self, _world: &World) -> Vec<Command> {
        vec![]
    }
    fn leave_idle(&self, _world: &World, _first: &Track) -> Vec<Command> {
        vec![]
    }
    fn tick(&self, _world: &World, _delta: f64, _commands: &mut Vec<Command>) {}
    /// Proc owned by an earlier buff cast, including when the triggering
    /// unit reports a contact without a player damage table.
    fn buff_on_contact(
        &self,
        _world: &World,
        _source: &Track,
        _target: usize,
    ) -> Option<(&'static str, Vec<Command>)> {
        None
    }
    fn event(
        &self,
        _world: &World,
        _track: &Track,
        _signal: Signal<'_>,
        _commands: &mut Vec<Command>,
    ) {
    }
    fn incoming(
        &self,
        _world: &World,
        amount: i64,
        _behind: bool,
        _draw: f64,
        _out: &mut Vec<Command>,
    ) -> i64 {
        amount
    }
    /// A surviving actor took damage that permits a hit reaction. Misses,
    /// invincibility, super armor and non-interrupting hits do not open it.
    fn after_hurt(&self, _world: &World, _out: &mut Vec<Command>) {}
    /// An additive chance to hit an otherwise evading target. Uses the same
    /// accuracy roll as the target's evasion and never bypasses immunity.
    fn accuracy_bonus(&self, _world: &World, _request: Request) -> f64 {
        0.
    }
    /// Per-hit attributes. Temporary bonuses must leave the actor's panel intact.
    fn damage_stats(&self, world: &World, _request: Request) -> crate::damage::TrialStats {
        world.actor().stats
    }
    /// Once per non-periodic settlement, including direct writes and delayed
    /// object hits. Contact-only reports and rejected attacks never reach it.
    fn after_damage(&self, _world: &World, _request: Request, _out: &mut Vec<Command>) {}
    /// A status for the surviving target of this contact, just before its HP write.
    fn status_before_damage(
        &self,
        _world: &World,
        _track: &Track,
        _target: usize,
    ) -> Option<(&'static str, f64)> {
        None
    }
    fn damage_input(
        &self,
        _world: &World,
        _request: Request,
        _key: &str,
        _bonus: f64,
    ) -> Option<crate::damage::DamageInput> {
        None
    }
    /// Only a direct contact carries the striking object's template.
    fn damage_input_from(
        &self,
        world: &World,
        request: Request,
        key: &str,
        bonus: f64,
        _object: Option<u32>,
    ) -> Option<crate::damage::DamageInput> {
        self.damage_input(world, request, key, bonus)
    }
    fn base_speed(&self, _r: Request) -> f64 {
        0.
    }
    fn walk_speed(&self, _world: &World) -> f64 {
        225.
    }
}
