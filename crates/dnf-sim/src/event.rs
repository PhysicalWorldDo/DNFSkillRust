use dnf_core::Tick;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Entity {
    Actor,
    Target,
    Object(u32),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SimEventKind {
    CastBegin {
        skill: u32,
    },
    Phase {
        entity: Entity,
        path: String,
    },
    Sound {
        entity: Entity,
        key: String,
    },
    Hit {
        source: Entity,
        target: Entity,
        key: String,
    },
    /// A normalized HP-ledger write from the 115us practice baseline.
    ///
    /// `amount` is the old laboratory's count unit (one per accepted write),
    /// not a verified final damage number. Damage-table input/power is not
    /// claimed by this event yet.
    Write {
        source: Entity,
        target: Entity,
        key: String,
        amount: u32,
    },
    ObjectSpawn {
        entity: Entity,
        object: u32,
    },
    ObjectFirstUpdate {
        entity: Entity,
        object: u32,
    },
    EffectSpawn {
        entity: Entity,
        path: String,
    },
    CastEnd,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SimEvent {
    pub tick: Tick,
    pub kind: SimEventKind,
}

impl SimEvent {
    pub fn new(tick: Tick, kind: SimEventKind) -> Self {
        Self { tick, kind }
    }
}
