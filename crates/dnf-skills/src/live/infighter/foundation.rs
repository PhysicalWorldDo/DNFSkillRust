//! The connected runs of attack boxes in these ANI files each describe
//! one punch. Only contact with an eligible target adds the ATK hit stop.
use super::{Command, Effect, FX, Plan, Signal, Track, Travel, When, World, basic, passive};
use crate::profile::{field, learned, record, row};

const SCREW_STEP: &str = "screwMoveScale";
const RAGE_SKID: u32 = 307;

pub(super) fn prepare(w: &World, p: &mut Plan) -> Result<(), &'static str> {
    for (when, cue) in p.stages.iter_mut().flat_map(|stage| &mut stage.cues) {
        if p.request.key.id == 292
            && let Command::Effect(fx) = cue
            && fx.name.ends_with("/atgorgeouscombination_05.ani")
        {
            // K204/K205. The two fist arcs share the 70 ms source
            // frames and hit stops with the actor. Weaving cuts the
            // active arc short without playing the remaining swings.
            fx.rate = None;
            fx.bound = true;
        }
        // Only frame-anchored hitboxes have a separate ATK stop. Older
        // time-based samples already include any pauses in the clock.
        let Command::Install(strike) = cue else {
            continue;
        };
        // Fake Twist opens its first box on frame zero, before any offset.
        if !matches!(when, When::Frame(_))
            && !(p.request.key.id == 298 && matches!(when, When::Enter))
        {
            continue;
        }
        // No generic 64 ms rectangle and no stop while missing. The
        // current frame and ATK "no blood" amount control both edges.
        strike.pause = None;
        if p.request.key.id == 287 {
            // Uppercut.skl maps the level column to percent by 0.21739
            // (100 / 460). Preserve the ratio, not the rounded HUD text.
            // The doll's reaction scale applies only once in the simulator.
            let skill = record(p.request.key);
            let base = row(skill, 1, 0);
            let lift = row(skill, p.request.level, 0);
            if base <= 0. || lift <= 0. {
                return Err("missingUppercutLift");
            }
            let atk = w
                .library()
                .table(p.request.key, &strike.slot)
                .ok_or("missingAttack")?;
            strike.launch = Some(atk.launch * lift / base);
        }
    }
    let stage = p.stages.first_mut().ok_or("invalidRule")?;
    if p.request.key.id == 287 {
        // Uppercut.skl: 200 units/s, braking at 1200 units/s². The
        // movement constants are unscaled. Travel::Slide multiplies
        // by the body rate and suspends displacement during hit stop.
        let data = &record(p.request.key).manifest["const"];
        let velocity = data[0].as_f64().ok_or("missingVelocity")?;
        let acceleration = data[1]
            .as_f64()
            .filter(|a| *a < 0.)
            .ok_or("missingAcceleration")?;
        stage.travel = Travel::Slide {
            speed: velocity / stage.rate.unwrap_or(p.rate),
            duration: -1000. * velocity / acceleration,
        };
    }
    if p.request.key.id == 290 && w.x_axis() == w.actor().pose.dir {
        // In the 190 units/s preset, K198 and K200 cover 705 and 717
        // screen pixels (2.4 per unit). Their mean divided by the
        // 144 ms integral of the SKL's 1500/-3800 curve gives 1.6775.
        let factor = 1.6775 * passive::walk_speed(w) / 190.;
        stage
            .cues
            .push((When::Enter, Command::Local(SCREW_STEP, factor)));
    }
    if p.request.key.id == 294 {
        approach(w, p)?;
    }
    if p.request.key.id == 307 {
        imperium_rage(w, p)?;
    }
    Ok(())
}

/// K197 / K198: a target is required for the awakened S shortcut.
/// This gate is independent of resource cost and cooldown.
pub fn infighter_missing_target(w: &World, key: dnf_catalog::SkillKey) -> bool {
    if (key.job, key.branch) != (14, 5) || w.selection().key.profession() != key.profession() {
        return false;
    }
    match key.id {
        294 => learned(w, 314) > 0 && approach_target(w).is_none(),
        307 => rage_target(w).is_none(),
        _ => false,
    }
}

fn approach_target(w: &World) -> Option<&dnf_sim::world::Target> {
    let passive = record(w.selection().key.profession().skill(314));
    // K300–303: reach the closer of two equally strong training
    // targets, regardless of which was summoned last. The guide can
    // be absent behind us or outside the lane (K296/297).
    strongest_in_reach(w, field(passive, 0))
}

// AIR220x05: action 162 failed skill_check before entering the dash.
// The base radius comes from ImperiumRage.skl, independent of 314.
fn rage_target(w: &World) -> Option<&dnf_sim::world::Target> {
    let rage = record(w.selection().key.profession().skill(307));
    strongest_in_reach(w, field(rage, 1))
}

// BAG219x04. The bag is centred at 1696 px. With the camera still,
// the three dashes end at 1575, 1815 and 1575 px (2.4 px per unit).
fn imperium_rage(w: &World, p: &mut Plan) -> Result<(), &'static str> {
    let target = rage_target(w).ok_or("noTarget")?;
    let from = w.actor().pose;
    let offsets = &record(p.request.key).manifest["const"];
    let near = offsets[1].as_f64().ok_or("missingOffset")?;
    let far = offsets[2].as_f64().ok_or("missingOffset")?;
    let dx = target.pose.x - from.x;
    // The [special feature] belongs to the whole tracked attack. The
    // white edge in BAG219x04 / RED231x01 survives every transition.
    // Stage ownership drops protection on the recovery cancel as well.
    for stage in &mut p.stages {
        stage.invincible = true;
    }
    let [dash, _, cross, second, back, third, _] = p.stages.as_mut_slice() else {
        return Err("invalidRule");
    };
    p.keep_facing = true;
    // BAG219x04 / RED231x01: the room's 228 grey drops to 112 in
    // 150 ms, holds until 2.15 s, then recovers through the final hit.
    // This clock begins on the first dash and spans the six hand-offs.
    let clock = |i: usize| {
        offsets[i]
            .as_u64()
            .and_then(|v| u32::try_from(v).ok())
            .ok_or("invalidRule")
    };
    let fade = clock(4)?;
    dash.cues.push((
        When::Enter,
        Command::DimRoom {
            alpha: u8::try_from(clock(7)?).map_err(|_| "invalidRule")?,
            fade_in: fade,
            hold: clock(6)?,
            fade_out: fade,
        },
    ));
    // Each dash has its own SPECTRUM header. BAG219 / RED231 stop
    // drawing the blue silhouettes immediately on the next attack.
    dash.bound_spectrum_mono = Some(true);
    cross.bound_spectrum_mono = Some(true);
    back.bound_spectrum_mono = Some(true);
    dash.turn = dx * f64::from(from.dir) < 0.;
    dash.travel = Travel::Ease(dx.abs() + near);
    dash.dy = target.pose.y - from.y;
    // SkidSpark follows the moving feet on the two crossovers. It keeps
    // the old direction after the actor turns to punch (BAG219x04).
    let skid = |file: &str| {
        let path = format!("{FX}imperiumrage/atimperiumrage{file}dash_00.ani");
        let mut fx = Effect::new(path).rate(1.);
        fx.group = Some(RAGE_SKID);
        (When::Enter, Command::Effect(fx))
    };
    cross.cues.push(skid("02"));
    back.cues.push(skid("03"));
    cross.travel = Travel::Ease(far - near);
    second.turn = true;
    back.travel = Travel::Ease(far - near);
    third.turn = true;
    Ok(())
}

// DUAL304–307: both bodies take the punches, but the dash tracks the
// nearer one on equal strength, independent of summon order (as in 294).
fn strongest_in_reach(w: &World, radius: f64) -> Option<&dnf_sim::world::Target> {
    let from = w.actor().pose;
    w.targets()
        .iter()
        .filter_map(move |target| {
            if target.hp <= 0 || target.mode == "immune" {
                return None;
            }
            let distance = (target.pose.x - from.x).hypot(target.pose.y - from.y);
            (distance <= radius).then_some((target, distance))
        })
        .max_by(|(a, da), (b, db)| a.start_hp.cmp(&b.start_hp).then_with(|| db.total_cmp(da)))
        .map(|(target, _)| target)
}

/// Awakening passive 314. At 2.4 screen pixels per unit the observed
/// independent 100 and 227 unit starts both end 60 units from the bag.
fn approach(w: &World, p: &mut Plan) -> Result<(), &'static str> {
    if learned(w, 314) == 0 {
        return Ok(());
    }
    let target = approach_target(w).ok_or("noTarget")?;
    let passive = record(p.request.key.profession().skill(314));
    let from = w.actor().pose;
    let dir = if target.pose.x == from.x {
        from.dir
    } else if target.pose.x > from.x {
        1
    } else {
        -1
    };
    let destination = [
        target.pose.x - f64::from(dir) * field(passive, 1),
        target.pose.y,
        from.z,
    ];
    // BAG191x06 and FAR195x01: departure dust stays where the actor
    // started. Both sets run their own 50/60 ms clocks through hit stop.
    let takeoff = dnf_sim::Pose { dir, ..from };
    let arrival = dnf_sim::Pose {
        x: destination[0],
        y: destination[1],
        ..takeoff
    };
    let dust = |at, clip: &str, depth| {
        let path = format!("{FX}bodyblow/atbodyblowlv95{clip}.ani");
        (
            When::Enter,
            Command::EffectAt(at, Effect::new(path).depth(depth)),
        )
    };
    p.stages[0].cues.extend([
        (When::Enter, Command::Face(dir)),
        dust(takeoff, "start_00", -1),
        dust(takeoff, "start_02", 1),
        (When::Enter, Command::Position(destination)),
        (When::Enter, Command::Rebase),
        dust(arrival, "endback_00", -1),
        dust(arrival, "endfront_04", 1),
    ]);
    Ok(())
}

pub(super) fn event(w: &World, t: &Track, s: Signal, out: &mut Vec<Command>) {
    match (t.skill(), t.index, s) {
        (290, 0, Signal::Travel) => screw_step(w, t, out),
        // Advance the dash first. A normal follower would still have the
        // previous update's position and would turn with the next punch.
        (307, 2 | 4, Signal::Travel) => out.push(Command::PlaceLayers(RAGE_SKID, t.pose)),
        // BAG219 and ICE222: each hand-off retains the previous pose for
        // approximately two 240 Hz frames. With the original ANI and ATK
        // clocks alone the 2nd and 3rd volleys start 24 and 40 ms early,
        // and the finishing punch plus recovery run 50–54 ms early.
        (307, 0..=5, Signal::Enter) => out.push(Command::Extend(8.)),
        _ => {}
    }
}

/// The held direction is sampled on cast. A connected punch suspends this
/// movement for the same ATK stop as the two attack cels.
fn screw_step(w: &World, t: &Track, out: &mut Vec<Command>) {
    let scale = t.value(SCREW_STEP);
    if scale <= 0. {
        return;
    }
    let marker = |tag| {
        t.motion
            .markers
            .iter()
            .find(|m| m.tag == tag)
            .map(|m| t.frame_start(m.frame as usize))
    };
    let (Some(start), Some(stop)) = (marker("start move"), marker("stop move")) else {
        return;
    };
    if t.elapsed < start {
        return;
    }
    // The first visible attacking pose already includes one movement
    // update, including during hit stop in K198.
    let elapsed = (t.elapsed + w.dt()).min(stop) - start;
    let dx = basic::braking(t, 290, 0, elapsed / 1000.);
    out.push(basic::position(t, (dx * scale).round()));
}
