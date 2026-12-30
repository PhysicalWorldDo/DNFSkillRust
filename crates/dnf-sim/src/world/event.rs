use dnf_core::SkillKey;
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct Event {
    pub time: f64,
    pub cast: u64,
    pub entity: u64,
    /// Entity that requested a registration. Zero is the caster.
    #[serde(skip)]
    pub parent: u64,
    pub skill: SkillKey,
    #[serde(flatten)]
    pub kind: EventKind,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum EventKind {
    Begin {
        rate: f64,
        level: u32,
        variant: u32,
    },
    End {
        reason: &'static str,
    },
    RejectCast {
        reason: &'static str,
    },
    Cost {
        mp: i64,
        cubes: i64,
        cooldown: f64,
    },
    StageCost {
        mp: i64,
    },
    Payment {
        mp: i64,
    },
    Motion {
        path: String,
        slot: String,
        rate: f64,
    },
    Install {
        slot: String,
        path: String,
        key: String,
    },
    Frame {
        frame: i32,
    },
    Summon {
        template: u32,
    },
    Register {
        object: u32,
        path: String,
    },
    Remove {
        object: u32,
    },
    FxCreate {
        path: String,
    },
    FxRelease {
        path: String,
    },
    /// The animation requested this cue, but its source binding is unknown.
    UnresolvedVoice {
        key: String,
        tag: String,
        reason: String,
    },
    Voice {
        /// Requested cue before resolving a sequence, group or random choice.
        key: String,
        actual: String,
        file: String,
        pan: f32,
        gain: f32,
        #[serde(skip_serializing_if = "Option::is_none")]
        duplicate_limit: Option<u32>,
    },
    VoiceStop {
        actual: &'static str,
    },
    Buff {
        key: &'static str,
        duration: f64,
    },
    RefreshBuff {
        key: &'static str,
        duration: f64,
    },
    Expire {
        key: &'static str,
    },
    Status {
        target: String,
        name: &'static str,
        duration: f64,
    },
    Incoming {
        accepted: i64,
    },
    Accept {
        target: String,
    },
    Write {
        target: String,
        /// Capture before subsequent hit reactions move the target. Sparse
        /// playback drains multiple writes after their victims have moved.
        #[serde(skip)]
        target_pose: crate::Pose,
        key: String,
        before: i64,
        after: i64,
        /// Resolved damage before capping it at the target's HP or locking HP.
        /// Display this on impact. Use `net` to account for actual HP loss.
        amount: i64,
        net: i64,
        critical: bool,
        damage_input: Option<crate::damage::DamageInput>,
    },
    Missing {
        kind_name: &'static str,
        name: String,
    },
    Shake {
        power: f64,
        duration: f64,
    },
    Input {
        key: String,
        down: bool,
    },
}
