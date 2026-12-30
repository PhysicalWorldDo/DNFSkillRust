use super::Request;

#[derive(Debug, Clone, Default)]
pub struct Cost {
    pub mp: i64,
    pub cubes: i64,
    pub hp: i64,
    pub cooldown: f64,
    pub on_guard: bool,
    pub on_end: bool,
    pub charges: usize,
}
#[derive(Debug, Clone)]
pub struct Plan {
    pub request: Request,
    pub name: String,
    pub rate: f64,
    pub stages: Vec<Stage>,
    /// Independent devices can accept a paid skill without entering a body
    /// animation. These commands are mutually exclusive with actor stages.
    pub autonomous: Vec<Command>,
    pub cost: Cost,
    /// Optional feedback for an exhausted skill. No cast or cost is created.
    pub cooldown_voice: Option<&'static str>,
    pub interrupt: bool,
    pub reaction: bool,
    pub cancel_reason: &'static str,
    pub keep_facing: bool,
    pub air: bool,
    pub basic: bool,
    /// Minimum start-to-start interval for repeating a held X.
    /// A hit can extend recovery without delaying the next input pulse.
    pub basic_repeat_ms: f64,
    pub parallel: bool,
    pub free: bool,
    pub weapon_pause: f64,
}
impl Plan {
    pub fn new(request: Request, name: impl Into<String>, rate: f64, stages: Vec<Stage>) -> Self {
        Self {
            request,
            name: name.into(),
            rate,
            stages,
            autonomous: Vec::new(),
            cost: Cost::default(),
            cooldown_voice: None,
            interrupt: false,
            reaction: false,
            cancel_reason: "chain",
            keep_facing: false,
            air: false,
            basic: false,
            basic_repeat_ms: 0.,
            parallel: false,
            free: false,
            weapon_pause: 60.,
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub enum Travel {
    #[default]
    Stay,
    Fall(f64),
    Ease(f64),
    Linear(f64),
    Slide {
        speed: f64,
        duration: f64,
    },
    ToFrame {
        dx: f64,
        frame: usize,
    },
    Speed {
        speed: f64,
        start: f64,
        stop: f64,
    },
}

#[derive(Debug, Clone)]
pub struct Strike {
    pub slot: String,
    pub key: String,
    pub pause: Option<f64>,
    pub sound: Option<String>,
    pub launch: Option<f64>,
    pub stagger: Option<f64>,
    pub box6: Option<[f64; 6]>,
    pub scale: f64,
    pub depth_scale: f64,
    pub trail: f64,
    pub open: f64,
    pub close: f64,
    pub relay: bool,
    pub relay_repeat: bool,
    pub scene_clock: bool,
    pub realtime: bool,
    pub pulses: u32,
    pub interval: f64,
    pub single: bool,
    /// Record a deduplicated overlap without resolving a hit on the target.
    pub contact_only: bool,
    pub grab: bool,
    pub closed: bool,
    pub direct: Option<usize>,
    pub max_contacts: Option<u32>,
    /// One overlap attempt per target, across all strikes with this group
    /// in the same cast. Use different groups for successive punches.
    pub shared_hit_group: Option<u32>,
    pub on_hit: Vec<Command>,
}

impl Strike {
    pub fn new(slot: impl ToString, key: impl ToString) -> Self {
        let key = key.to_string();
        let key = if key.parse::<u32>().is_ok() {
            format!("attack{key}")
        } else {
            key
        };
        Self {
            slot: slot.to_string(),
            key,
            pause: None,
            sound: None,
            launch: None,
            stagger: None,
            box6: None,
            scale: 1.,
            depth_scale: 1.,
            trail: 0.,
            open: 0.,
            close: f64::INFINITY,
            relay: false,
            relay_repeat: false,
            scene_clock: false,
            realtime: false,
            pulses: 1,
            interval: 100.,
            single: false,
            contact_only: false,
            grab: false,
            closed: false,
            direct: None,
            max_contacts: None,
            shared_hit_group: None,
            on_hit: vec![],
        }
    }
    pub fn contact_only() -> Self {
        Self {
            contact_only: true,
            sound: Some(String::new()),
            ..Self::new(-1, "").pause(0.)
        }
    }
    pub fn pause(mut self, ms: f64) -> Self {
        self.pause = Some(ms);
        self
    }
    pub fn area(mut self, b: [f64; 6]) -> Self {
        self.box6 = Some(b);
        self
    }
    pub fn radius(self, r: f64) -> Self {
        self.area([-r, -r * 0.45, -30., 2. * r, r * 0.9, 220.])
    }
    pub fn pulses(mut self, n: u32, ms: f64) -> Self {
        self.pulses = n.max(1);
        self.interval = ms;
        self
    }
    pub fn window(mut self, open: f64, close: f64) -> Self {
        self.open = open;
        self.close = close;
        self
    }
    pub fn then(mut self, command: Command) -> Self {
        self.on_hit.push(command);
        self
    }
    pub fn once(mut self) -> Self {
        self.single = true;
        self
    }
}

#[derive(Debug, Clone, Copy)]
pub enum HoldPoint {
    Fraction(f64),
    Milliseconds(f64),
}
impl HoldPoint {
    pub fn reached(self, elapsed: f64, limit: f64) -> bool {
        match self {
            Self::Fraction(f) => elapsed >= limit * f,
            Self::Milliseconds(ms) => elapsed >= ms,
        }
    }
}
#[derive(Debug, Clone)]
pub struct Stage {
    pub motion: String,
    pub name: String,
    pub rate: Option<f64>,
    pub first_delay: Option<f64>,
    pub duration: Option<f64>,
    pub start_frame: usize,
    pub scale: f64,
    pub travel: Travel,
    pub dy: f64,
    pub arc: Option<(f64, f64)>,
    pub contact_interval: f64,
    /// Keep the object's or timer's collision cadence while the caster is idle.
    pub substep_while_idle: bool,
    pub contact_on_pose: bool,
    pub summon: bool,
    pub cue_on_spawn: bool,
    pub air_state: bool,
    pub contact_on_register: bool,
    pub previous_interval: bool,
    pub order: i8,
    pub strike: Option<Strike>,
    pub armor: bool,
    pub invincible: bool,
    pub guard: f64,
    pub reduction: f64,
    pub steer: bool,
    pub turn: bool,
    pub hold: Option<(HoldPoint, f64)>,
    pub repeat: bool,
    /// This skill's shortcut may queue a follow-up on the current stage.
    pub follow_shortcut: Option<u32>,
    pub last_pose: bool,
    /// Carry bound draws into this stage and adopt its animation rate.
    pub carry_layers: bool,
    /// Some dashes leave a pose at takeoff and remove the entire trail
    /// when the actor changes motion. Some(true) also replaces its RGB.
    pub bound_spectrum_mono: Option<bool>,
    pub manual_voice: bool,
    pub manual_media: bool,
    pub cues: Vec<(When, Command)>,
    pub(crate) object_draw: Option<Box<BoundObjectDraw>>,
}

impl Stage {
    pub fn new(motion: impl ToString) -> Self {
        Self {
            motion: motion.to_string(),
            name: String::new(),
            rate: None,
            first_delay: None,
            duration: None,
            start_frame: 0,
            scale: 1.,
            travel: Travel::Stay,
            dy: 0.,
            arc: None,
            contact_interval: 5.,
            substep_while_idle: false,
            contact_on_pose: false,
            summon: false,
            cue_on_spawn: false,
            air_state: false,
            contact_on_register: false,
            previous_interval: false,
            order: 0,
            strike: None,
            armor: false,
            invincible: false,
            guard: 0.,
            reduction: 0.,
            steer: false,
            turn: false,
            hold: None,
            repeat: false,
            follow_shortcut: None,
            last_pose: false,
            carry_layers: false,
            bound_spectrum_mono: None,
            manual_voice: false,
            manual_media: false,
            cues: vec![],
            object_draw: None,
        }
    }
    pub fn named(mut self, name: impl Into<String>) -> Self {
        self.name = name.into();
        self
    }
    pub fn rate(mut self, r: f64) -> Self {
        self.rate = Some(r);
        self
    }
    pub fn ms(mut self, ms: f64) -> Self {
        self.duration = Some(ms);
        self
    }
    pub fn strike(mut self, attack: Strike) -> Self {
        self.strike = Some(attack);
        self
    }
    pub fn hit(self, slot: impl ToString, key: impl ToString) -> Self {
        self.strike(Strike::new(slot, key))
    }
    pub fn travel(mut self, t: Travel) -> Self {
        self.travel = t;
        self
    }
    pub fn dx(self, dx: f64) -> Self {
        self.travel(Travel::Ease(dx))
    }
    pub fn arc(mut self, arc: f64, z: f64) -> Self {
        self.arc = Some((arc, z));
        self
    }
    pub fn scale(mut self, scale: f64) -> Self {
        self.scale = scale;
        self
    }
    pub fn whole(mut self) -> Self {
        self.contact_interval = 0.;
        self
    }
    pub fn armor(mut self) -> Self {
        self.armor = true;
        self
    }
    pub fn invincible(mut self) -> Self {
        self.invincible = true;
        self
    }
    pub fn steer(mut self) -> Self {
        self.steer = true;
        self
    }
    pub fn timer(name: &'static str, duration: f64) -> Self {
        Self::new("").named(name).ms(duration)
    }
    pub fn timeline(self) -> Command {
        Command::Timeline(Box::new(self))
    }
    pub fn pulses(mut self, tag: &'static str, first: f64, period: f64, count: u32) -> Self {
        for i in 0..count {
            self = self.at(first + i as f64 * period, Command::Trigger(tag));
        }
        self
    }
    pub fn manual_media(mut self) -> Self {
        self.manual_media = true;
        self
    }
    pub fn manual_voice(mut self) -> Self {
        self.manual_voice = true;
        self
    }
    pub fn last_pose(mut self) -> Self {
        self.last_pose = true;
        self
    }
    pub fn repeat(mut self) -> Self {
        self.repeat = true;
        self
    }
    pub fn follow_shortcut(mut self, skill: u32) -> Self {
        self.follow_shortcut = Some(skill);
        self
    }
    pub fn hold(mut self, at: f64, ms: f64) -> Self {
        self.hold = Some((HoldPoint::Fraction(at), ms));
        self
    }
    pub fn hold_at(mut self, at_ms: f64, ms: f64) -> Self {
        self.hold = Some((HoldPoint::Milliseconds(at_ms), ms));
        self
    }
    pub fn on(mut self, at: When, command: impl Into<Command>) -> Self {
        self.cues.push((at, command.into()));
        self
    }
    pub fn enter(self, c: impl Into<Command>) -> Self {
        self.on(When::Enter, c)
    }
    pub fn frame(self, n: i32, c: impl Into<Command>) -> Self {
        self.on(When::Frame(n), c)
    }
    pub fn at(self, t: f64, c: impl Into<Command>) -> Self {
        self.on(When::Time(t), c)
    }
    pub fn exit(self, c: impl Into<Command>) -> Self {
        self.on(When::Exit, c)
    }
}

/// Identity of one create-draw-only-object rule in the original parent ANI.
/// The slot counts *all* rules, including ordinary attached child layers.
/// Both paths are canonical. The arguments identify the source rule and do
/// not override the position of the measured instance.
#[derive(Debug, Clone, Copy)]
pub struct ObjectDrawRule<'a> {
    pub object: u32,
    pub parent: &'a str,
    pub frame: i32,
    pub slot: usize,
    pub child: &'a str,
    pub args: [f64; 3],
}

#[derive(Debug, Clone)]
pub(crate) struct BoundObjectDraw {
    pub object: u32,
    pub parent: String,
    pub frame: i32,
    pub slot: usize,
    pub args: [f64; 3],
    pub cue: usize,
    pub when: When,
    pub effect: Effect,
}

#[derive(Debug, Clone)]
pub struct Spawn {
    pub request: Option<super::Request>,
    pub origin: Option<crate::Pose>,
    pub id: u32,
    pub stage: Stage,
    pub motion: usize,
    pub offset: [f64; 3],
    pub velocity: [f64; 3],
    /// Measured local displacement at each change of velocity, in ms.
    /// If present, hold the last point instead of extrapolating past it.
    pub waypoints: Vec<(f64, [f64; 3])>,
    pub delay: f64,
    pub follow: bool,
    pub anchor: Option<usize>,
    pub hidden: bool,
    pub depth: i32,
    pub frame_boxes: bool,
    pub next_update: bool,
    pub draw_first: bool,
    /// Reflect the root sprite around its ANI pivot, independently of facing.
    pub draw_flip: [bool; 2],
    pub face: Option<i32>,
}
impl Spawn {
    /// Bind one measured, independent effect by its index in `stage.cues`.
    /// A successful binding replaces the template only if the cue is due in
    /// the same update and the loaded rule still matches at the parent frame.
    pub fn replace_draw_only_object(&mut self, cue: usize, rule: ObjectDrawRule<'_>) -> bool {
        let Some((when, Command::Effect(effect))) = self.stage.cues.get(cue) else {
            return false;
        };
        let scheduled = match *when {
            When::Enter => rule.frame == 0,
            When::Time(ms) => {
                ms.is_finite() && ms >= 0. && ms < self.stage.duration.unwrap_or(f64::INFINITY)
            }
            _ => false,
        };
        if self.stage.object_draw.is_some()
            || self.id != rule.object
            || self.stage.motion != rule.parent
            || self.draw_first
            || rule.frame < 0
            || !rule.args.iter().all(|arg| arg.is_finite())
            || !scheduled
            || effect.name != rule.child
            || !effect.life.is_some_and(|ms| ms.is_finite() && ms > 0.)
            || effect.rate.is_some_and(|r| !r.is_finite() || r <= 0.)
            || !effect.scale.is_finite()
            || effect.scale <= 0.
            || !effect.draw_scale.iter().all(|n| n.is_finite() && *n > 0.)
            || !effect.angle_rad.is_finite()
            || !effect.offset.iter().all(|n| n.is_finite())
            || effect.bound
            || effect.follow
            || effect.target.is_some()
        {
            return false;
        }
        self.stage.object_draw = Some(Box::new(BoundObjectDraw {
            object: rule.object,
            parent: rule.parent.to_owned(),
            frame: rule.frame,
            slot: rule.slot,
            args: rule.args,
            cue,
            when: *when,
            effect: effect.clone(),
        }));
        true
    }

    pub fn new(id: u32, key: impl ToString) -> Self {
        let key = key.to_string();
        let mut stage = Stage::new("").rate(1.);
        if !key.is_empty() {
            stage.strike = Some(Strike::new("", key).pause(0.));
        }
        Self {
            request: None,
            origin: None,
            id,
            stage,
            motion: 0,
            offset: [0.; 3],
            velocity: [0.; 3],
            waypoints: Vec::new(),
            delay: 0.,
            follow: false,
            anchor: None,
            hidden: false,
            depth: 1,
            frame_boxes: false,
            next_update: false,
            draw_first: false,
            draw_flip: [false; 2],
            face: None,
        }
    }
    pub fn source(mut self, r: super::Request) -> Self {
        self.request = Some(r);
        self
    }
    pub fn depth(mut self, d: i32) -> Self {
        self.depth = d;
        self
    }
    pub fn relay(self) -> Self {
        self.map_hit(|mut s| {
            s.relay = true;
            s
        })
    }
    pub fn scene_clock(self) -> Self {
        self.map_hit(|mut s| {
            s.scene_clock = true;
            s
        })
    }
    pub fn on(mut self, when: When, op: impl Into<Command>) -> Self {
        self.stage.cues.push((when, op.into()));
        self
    }
    pub fn from(mut self, p: crate::Pose) -> Self {
        self.origin = Some(p);
        self
    }
    pub fn path(mut self, name: impl ToString) -> Self {
        self.stage.motion = name.to_string();
        self
    }
    pub fn motion(mut self, n: usize) -> Self {
        self.motion = n;
        self
    }
    pub fn at(mut self, x: f64, y: f64, z: f64) -> Self {
        self.offset = [x, y, z];
        self
    }
    pub fn x(mut self, x: f64) -> Self {
        self.offset[0] = x;
        self
    }
    pub fn speed(mut self, v: f64) -> Self {
        self.velocity[0] = v;
        self
    }
    pub fn life(mut self, t: f64) -> Self {
        self.stage.duration = Some(t);
        self
    }
    pub fn rate(mut self, r: f64) -> Self {
        self.stage.rate = Some(r);
        self
    }
    pub fn delay(mut self, d: f64) -> Self {
        self.delay = d;
        self
    }
    pub fn follow(mut self) -> Self {
        self.follow = true;
        self
    }
    pub fn scale(mut self, s: f64) -> Self {
        self.stage.scale = s;
        self
    }
    pub fn hide(mut self) -> Self {
        self.hidden = true;
        self
    }
    pub fn strike(mut self, s: Strike) -> Self {
        self.stage.strike = Some(s);
        self
    }
    pub fn map_hit(mut self, f: impl FnOnce(Strike) -> Strike) -> Self {
        self.stage.strike = self.stage.strike.take().map(f);
        self
    }
    pub fn radius(self, r: f64) -> Self {
        self.map_hit(|s| s.radius(r))
    }
    pub fn area(self, b: [f64; 6]) -> Self {
        self.map_hit(|s| s.area(b))
    }
    pub fn pulses(self, n: u32, i: f64) -> Self {
        self.map_hit(|s| s.pulses(n, i))
    }
    /// Repeated hits on active ANI frames, scheduled independently of hit stop.
    pub fn timed_frames(mut self, n: u32, span: f64) -> Self {
        self.frame_boxes = true;
        self.map_hit(|mut hit| {
            hit.realtime = true;
            hit.pulses(n, span / n.max(1) as f64)
        })
    }
    pub fn frame_boxes(mut self) -> Self {
        self.frame_boxes = true;
        self
    }
    pub fn cue_on_spawn(mut self) -> Self {
        self.stage.cue_on_spawn = true;
        self
    }
    pub fn draw_first(mut self) -> Self {
        self.draw_first = true;
        self
    }
    pub fn next_update(mut self) -> Self {
        self.next_update = true;
        self
    }
    pub fn target(mut self, t: usize) -> Self {
        self.anchor = Some(t);
        self
    }
    pub fn lock(self, t: usize) -> Self {
        self.target(t).map_hit(|mut s| {
            s.direct = Some(t);
            s
        })
    }
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum When {
    Enter,
    Frame(i32),
    Time(f64),
    Exit,
    Block,
    Contact,
    Button(&'static str),
    Marker(&'static str),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Effect {
    /// A group is scoped to one cast. Its layers may outlive stage changes.
    pub group: Option<u32>,
    /// World milliseconds between this instance's registration and release.
    /// Independent from animation speed, pauses and other draws of the same file.
    pub life: Option<f64>,
    pub hold_last: bool,
    /// Local image reflections, independent of the owner's facing.
    pub draw_flip: [bool; 2],
    pub glide: Option<(usize, f64)>,
    pub crimson: bool,
    pub sync_frame: Option<(usize, f64)>,
    pub face: Option<i32>,
    pub separate: Option<&'static str>,
    pub name: String,
    pub offset: [f64; 3],
    pub rate: Option<f64>,
    pub scale: f64,
    /// Additional X/Y draw multipliers. Do not scale the contact volume.
    pub draw_scale: [f64; 2],
    /// Extra rotation of this instance's root sprite, in ANI radians.
    pub angle_rad: f64,
    pub depth: i32,
    pub follow: bool,
    pub bound: bool,
    pub target: Option<usize>,
}
impl Effect {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            face: None,
            group: None,
            life: None,
            hold_last: false,
            draw_flip: [false; 2],
            separate: None,
            glide: None,
            crimson: false,
            sync_frame: None,
            name: name.into(),
            offset: [0.; 3],
            rate: None,
            scale: 1.,
            draw_scale: [1.; 2],
            angle_rad: 0.,
            depth: 1,
            follow: false,
            bound: false,
            target: None,
        }
    }
    pub fn at(mut self, x: f64, y: f64, z: f64) -> Self {
        self.offset = [x, y, z];
        self
    }
    pub fn depth(mut self, depth: i32) -> Self {
        self.depth = depth;
        self
    }
    pub fn behind(mut self) -> Self {
        self.depth = -1;
        self
    }
    pub fn attach(mut self) -> Self {
        self.follow = true;
        self.bound = true;
        self
    }
    pub fn scale(mut self, r: f64) -> Self {
        self.scale = r;
        self
    }
    pub fn draw_scale(mut self, x: f64, y: f64) -> Self {
        self.draw_scale = [x, y];
        self
    }
    pub fn rate(mut self, r: f64) -> Self {
        self.rate = Some(r);
        self
    }
}
#[derive(Debug, Clone)]
pub enum Command {
    Refuse(&'static str),
    Parallel(super::Request, Vec<Command>),
    Cast(super::Request),
    Instant(Request, Vec<Command>),
    Equip(&'static str, f64),
    Begin(Box<Plan>),
    FollowUp(Box<Plan>),
    /// Advance a queued basic through the same combo counter as a fresh X.
    ChainBasic,
    Conclude(&'static str),
    StageCost(i64),
    Schedule(f64, Vec<Command>),
    Timeline(Box<Stage>),
    /// On interruption, leave the stage's animation and pending time cues
    /// running at the hand-off pose, without a body or direct contact.
    DetachMotion { speed: f64 },
    Trigger(&'static str),
    Remember(usize),
    Dispel(usize, &'static str),
    RemoveEntity(u64),
    ClearLayers(Option<u32>),
    PauseLayers(f64),
    PlaceLayers(u32, crate::Pose),
    /// Set opacity for a group of independent draws owned by this cast.
    LayerAlpha(u32, u8),
    ContinueMotion(String),
    ObjectMotion(String, f64),
    ClockAt(f64),
    PulseStart(f64),
    Fields(Vec<[f64; 6]>),
    EndTimer(&'static str),
    RepeatHit(usize),
    Rehit(usize),
    Scatter(Effect, f64, f64),
    ConsumeSamples(usize),
    RandomEffect(Vec<Command>, Vec<Command>),
    Chance(f64, Vec<Command>),
    Spawn(Box<Spawn>),
    Effect(Effect),
    /// A delayed draw whose anchor belongs to an earlier pose.
    EffectAt(crate::Pose, Effect),
    /// A cast-owned background fade with its own wall-time clock, in milliseconds.
    DimRoom {
        alpha: u8,
        fade_in: u32,
        hold: u32,
        fade_out: u32,
    },
    Shake {
        duration: f64,
        power: f64,
    },
    Voice(String),
    /// Stop this cast's matching resolved tag without changing the group cursor.
    StopVoice(&'static str),
    Buff(&'static str, f64),
    RemoveBuff(&'static str),
    Branch(Box<Stage>),
    Owner(Request),
    Local(&'static str, f64),
    Set(&'static str, f64),
    Add(&'static str, f64),
    Hp(i64),
    Mp(i64),
    Shock(usize, f64),
    Electric(usize, f64),
    Mark {
        target: usize,
        name: &'static str,
        stacks: u32,
        until: f64,
        expire_key: &'static str,
    },
    Status(usize, &'static str, f64),
    Periodic {
        target: usize,
        key: &'static str,
        interval: f64,
        delay: Option<f64>,
        duration: f64,
    },
    Install(Strike),
    Targeted(usize, Strike),
    Interval(f64),
    Retime(usize, f64),
    Recover(f64),
    Rebase,
    Show,
    Defer,
    PauseCaster,
    Recheck,
    HoldPose,
    Scale(f64),
    /// Modulate the current motion and its static layers without ending the object.
    DrawAlpha(u8),
    Swung,
    Armor(bool),
    Invincible(bool),
    Release(usize),
    Launch(usize, [f64; 3]),
    Clear,
    Close,
    Extend(f64),
    Limit(f64),
    Seek(usize),
    /// Repeat the ANI's marked interval while keeping the stage's remaining time.
    RepeatMotion,
    /// Wrap the entire looped ANI without restarting the object or clearing hits.
    LoopClip,
    Pause(f64),
    Next,
    Finish,
    StopAfter,
    Goto(usize),
    Face(i32),
    Move([f64; 3]),
    Position([f64; 3]),
    PullTarget(usize, [f64; 3]),
    MoveTarget(usize, [f64; 3]),
    Incoming(i64),
    Cooldown(u32, f64),
    Direct(usize, String),
    /// A repeated damage write on the same victim. Retain the first
    /// overlap in target-local space without performing another hit test.
    RepeatImpact {
        target: usize,
        key: String,
        offset: crate::Pose,
        effect: crate::media::HitEffect,
    },
    /// A linked skill's HIT BY ATTACKINFO uses the given ATK on an
    /// existing victim. It does not replace the source's collision list.
    DirectAttack {
        target: usize,
        key: String,
        slot: String,
    },
    RemoveObjects(u32),
    Recall(Vec<u32>),
    Object(u64, Vec<Command>),
    Hide,
    Key(String),
}
impl From<Spawn> for Command {
    fn from(o: Spawn) -> Self {
        Self::Spawn(Box::new(o))
    }
}
impl From<Effect> for Command {
    fn from(o: Effect) -> Self {
        Self::Effect(o)
    }
}
