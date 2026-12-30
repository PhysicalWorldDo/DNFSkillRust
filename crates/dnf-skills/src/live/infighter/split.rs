//! Repeated shortcuts can be buffered during a punch or used after recovery.
//! Only the opening action pays and starts the cooldown.
use super::{
    ATTACK, BODY, Command, Effect, FX, Plan, Signal, Stage, Strike, Track, Travel, When, World,
};
use crate::profile::{field, record};
use dnf_sim::rule::Request;

const STORM: &str = "stormFistSecond";
const STORM_RATE: &str = "stormFistAcceleration";
const SECOND: &str = "brutalCombinationSecond";
const FINISH: &str = "brutalCombinationFinish";
const QUEUED: &str = "infighterNextPunch";

#[derive(Clone, Copy, Debug)]
pub struct InfighterFollowUp {
    pub period_ms: f64,
    pub remaining_ms: f64,
}

const STORM_WINDOW: f64 = 10000.;

/// A paid punch hands its remaining time to a buff after recovery. Read
/// both phases without restarting the clock on a change of shortcut.
pub fn infighter_follow_up(w: &World, id: u32) -> Option<InfighterFollowUp> {
    let key = w.selection().key;
    if (key.job, key.branch) != (14, 5)
        || w.actor().variants.get(&id) != Some(&2)
        || w.cooldown(id) <= 0.
    {
        return None;
    }
    let (period_ms, buffs): (_, &[&str]) = match id {
        308 => (STORM_WINDOW, &[STORM]),
        311 => (
            field(record(key.profession().skill(id)), 4),
            &[SECOND, FINISH],
        ),
        _ => return None,
    };
    let remaining_ms = match w.active().filter(|t| t.skill() == id) {
        Some(t) => active_window(w, t)?.1,
        None => buffs.iter().find_map(|&name| w.buffs().get(name))?.until - w.now(),
    };
    (remaining_ms > 0.).then_some(InfighterFollowUp {
        period_ms,
        remaining_ms,
    })
}

pub(super) fn prepare(w: &World, p: &mut Plan) -> Result<(), &'static str> {
    let id = p.request.key.id;
    match (id, p.request.variant) {
        (308, 0 | 1) => {
            if p.request.variant == 1 {
                for stage in &mut p.stages {
                    stage.reduction = 0.70;
                }
            }
            let first = p.stages.first_mut().ok_or("invalidRule")?;
            let clock = super::tension::storm_attack_clock(w, first.rate.unwrap_or(p.rate));
            // One "start attack" marker opens the same box through cel 29.
            // Keep its activation and ATK stop on actor ticks even when
            // collision checks are subdivided. Ten runs of ten punches
            // give a 105.648 ms period at the trial's ordinary speed.
            let tick = w.base_step();
            let actor_time = |ms: f64| (ms / tick).ceil() * tick;
            for (when, cmd) in &mut first.cues {
                let When::Time(at) = when else { continue };
                match cmd {
                    Command::Install(strike) => {
                        *at = actor_time(*at) * clock;
                        strike.open = *at;
                        strike.interval *= clock;
                        strike.pause = strike.pause.map(actor_time);
                    }
                    Command::PulseStart(start) => {
                        *at = actor_time(*at) * clock;
                        *start = *at;
                    }
                    _ => {}
                }
            }
        }
        (309, 1) => {
            // MISS56 and the independent PRE58 control both hold the pose
            // with no bag. The stop belongs to the slam, once per cast.
            let stage = p.stages.first_mut().ok_or("invalidRule")?;
            let cue = stage.cues.iter().find_map(|(when, cmd)| {
                let Command::Install(strike) = cmd else {
                    return None;
                };
                let stop = w.library().table(p.request.key, &strike.slot)?.pause?;
                Some((*when, Command::Pause(stop)))
            });
            stage.cues.push(cue.ok_or("invalidRule")?);
        }
        (309, 2) => {
            p.cost.charges = 2;
            p.cost.cooldown = 25000.;
        }
        (311, 0 | 1) => {
            // C02/UI7 and C16/MISS38. Trail02N/D stays at the hit2
            // world position when syncBodyX advances the actor. Its 50 ms
            // cels take 35/36 ms each and hold through the 60 ms stop.
            for stage in &mut p.stages {
                for (_, cue) in &mut stage.cues {
                    if let Command::Effect(fx) = cue
                        && fx.name.ends_with("/atbrutalcombination02front_02.ani")
                    {
                        fx.rate = None;
                        fx.bound = true;
                    }
                }
            }
        }
        (308 | 311, 2) => {
            let open = match id {
                308 if w.has(STORM) => Some(STORM),
                311 if w.has(SECOND) => Some(SECOND),
                311 if w.has(FINISH) => Some(FINISH),
                _ => None,
            };
            // A training cooldown refresh starts a new chain.
            if let Some(part) = open
                && w.cooldown(id) > 0.
            {
                *p = follow_up(w, p.request, p.rate, part)?;
            } else if id == 311 {
                track(w, p, 3, true)?;
            }
        }
        _ => {}
    }
    Ok(())
}

fn follow_up(
    w: &World,
    request: Request,
    rate: f64,
    part: &'static str,
) -> Result<Plan, &'static str> {
    let stage = match part {
        STORM => {
            // Both halves have five object-time pulses (150 ms). The
            // second clip already has a hit box on frame 0.
            let mut stage = Stage::new(format!("{BODY}stormfistvpattack2_body.ani"))
                .dx(0.)
                .strike(
                    Strike::new(format!("{ATTACK}stormfistattack.atk"), "vpAttack2")
                        .pause(0.)
                        .pulses(5, 150. / rate),
                );
            for layer in [
                "vpattack2_02",
                "vpattack2_16",
                "vphand_00",
                "vpsmokefront_00",
            ] {
                let mut fx = Effect::new(format!("{FX}stormfist/vp/atstormfist{layer}.ani"));
                fx.follow = true;
                stage.cues.push((When::Enter, fx.into()));
            }
            stage
        }
        SECOND | FINISH => {
            let (clip, slot, frame, layer) = if part == SECOND {
                ("2", 2, 2, "02front_02")
            } else {
                ("finish", 3, 3, "finish_09")
            };
            // The body's own attack boxes open on frame 3 in both clips.
            Stage::new(format!("{BODY}brutalcombinationvp02_{clip}_body.ani"))
                .dx(0.)
                .strike(
                    Strike::new(format!("{ATTACK}brutalcombinationattack{slot}.atk"), slot)
                        .pause(0.),
                )
                .frame(
                    frame,
                    Effect::new(format!(
                        "{FX}brutalcombination/atbrutalcombination{layer}.ani"
                    ))
                    .depth(if part == FINISH { 2 } else { 1 }),
                )
        }
        _ => return Err("invalidRule"),
    }
    .named(part)
    .rate(rate)
    .manual_media();
    w.library()
        .motion(request.key, &stage.motion, rate)
        .ok_or("missingMotion")?;
    let mut plan = Plan::new(request, part, rate, vec![stage]);
    plan.free = true;
    if request.key.id == 311 {
        track(w, &mut plan, 1, false)?;
    }
    Ok(plan)
}

fn track(w: &World, p: &mut Plan, frame: usize, opening: bool) -> Result<(), &'static str> {
    let origin = w.actor().pose;
    let Some(target) = w
        .targets()
        .iter()
        .filter(|b| {
            b.hp > 0
                && b.mode != "immune"
                && (b.pose.x - origin.x).hypot(b.pose.y - origin.y) <= 550.
        })
        .max_by_key(|b| b.start_hp)
    else {
        // MISS44 + K46: with no bag, R cannot start action 166 on VP2.
        // Check before cost or cooldown. Only the opening was tested
        // without a target, so don't discard a pending follow-up here.
        return if opening { Err("noTarget") } else { Ok(()) };
    };
    let first = p.stages.first_mut().ok_or("invalidRule")?;
    let dx = target.pose.x - origin.x;
    first.turn = dx * f64::from(origin.dir) < 0.;
    p.keep_facing = true;
    first.travel = Travel::ToFrame {
        dx: (dx.abs() - 60.).max(0.),
        frame,
    };
    first.dy = target.pose.y - origin.y;
    Ok(())
}

pub(super) fn exempt_from_first_buffer(t: &Track) -> bool {
    (t.skill(), t.variant()) == (309, 1)
        || ((t.skill(), t.variant()) == (311, 2) && t.stage.name != FINISH)
}

pub(super) fn speed_bonus(t: &Track) -> f64 {
    if t.skill() == 308 && t.variant() != 2 && t.index == 0 {
        t.value(STORM_RATE)
    } else {
        0.
    }
}

pub(super) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    match (t.skill(), t.variant(), t.index, s) {
        // MISS31/49, the menu controls and the release samples put
        // 0.803 ms per contact beyond the ATK stops, one collision
        // slice at 7142 speed. Carry it into the barrage's recovery.
        // Each pulse starts a fresh target set. Two bags share the stop.
        (308, 0 | 1, 0, Signal::Contact(_)) if t.targets.len() == 1 => {
            out.push(Command::Extend(w.dt()));
        }
        (308, 0 | 1, 0, Signal::Button("jump")) if !w.held("down") => out.push(Command::Goto(1)),
        (308, 0 | 1, 0, Signal::Button("X" | "A")) => {
            // K47 Qpress2 accelerates the barrage on one extra press.
            // The late K48 probes instead shorten only its remaining
            // part. Model the four windows with SKL static[1..=2].
            let skill = record(t.request().key);
            let count = field(skill, 1);
            let time = t.elapsed / t.motion.clock.duration_ms;
            let left = (count - (time * count).floor()).max(0.);
            let rate = field(skill, 2) * left / (100. * count);
            out.push(Command::Local(STORM_RATE, rate.max(t.value(STORM_RATE))));
        }
        (308, _, 0, Signal::Travel) if w.x_axis() == t.pose.dir => {
            let stop = if t.stage.name == STORM { 13 } else { 12 };
            if t.variant() != 2 || t.frame < stop {
                out.extend([
                    Command::Move([120. * w.dt() / 1000., 0., 0.]),
                    Command::Rebase,
                ]);
            }
        }
        (309, 2, 0, Signal::Enter) => out.push(Command::Cooldown(297, 0.)),
        (309, 2, _, Signal::Contact(i)) if w.targets()[i].can_hold_in_place() => {
            // WORM266x02: forced control holds Stay. The fixture does
            // not share the mobile victim's displacement or stun.
            out.push(Command::Status(i, "overpower", 1000.));
        }
        (309, 2, _, Signal::Contact(i)) if w.targets()[i].grabbable() => {
            out.extend([
                Command::Status(i, "overpower", 1000.),
                Command::Status(i, "stun", 1000.),
            ]);
        }
        // Tension is awarded before Contact. A punch reaching 100 on
        // impact must not upgrade itself or the next target in this sweep.
        (311, 1, 0, Signal::Contact(i)) if t.value("infighterAggressiveCast") != 0. => {
            let victim = &w.targets()[i];
            if victim.can_hold_in_place() {
                // WORM269x02 and REDWORM279 resume Stay during the slam.
                // Use the remaining first motion as a wall-time hold.
                // Counting the actor's pause here as well delays IMG 13
                // by a full hit stop on both independent takes.
                out.push(Command::Status(
                    i,
                    "overpower",
                    (t.limit - t.elapsed).max(0.),
                ));
            } else if victim.grabbable() {
                out.push(Command::Status(i, "overpower", 1000.));
            }
        }
        (311, 0, 1, Signal::Travel) | (311, 1, 0, Signal::Travel) => second_punch(t, out),
        (311, 2, 0, Signal::Travel) => slam_travel(t, out),
        (308 | 311, 2, 0, _) => chain(w, t, s, out),
        _ => {}
    }
}

// C01/C16 and UI0/UI3: syncBodyX snaps 144 display pixels at 2.4x,
// even on MISS38. backMove covers the opposite distance over one cel.
// Use the same local clock for the pose and attack box so a stop on
// the first bag delays the step, and a second contact can stop it too.
fn second_punch(t: &Track, out: &mut Vec<Command>) {
    let marker = |name| t.motion.markers.iter().find(|m| m.tag == name);
    let Some(sync) = marker("syncBodyX") else {
        return;
    };
    if t.elapsed < t.frame_start(sync.frame as usize) {
        return;
    }
    let (Some(back), Some(stop)) = (marker("backMove"), marker("backMoveStop")) else {
        return;
    };
    let Some(&dx) = back.values.first() else {
        return;
    };
    let start = t.frame_start(back.frame as usize);
    let end = t.frame_start(stop.frame as usize);
    let remaining = ((end - t.elapsed) / (end - start).max(1.)).clamp(0., 1.);
    let x = t.from.x - f64::from(t.pose.dir) * (dx * remaining).round();
    out.push(Command::Position([x, t.pose.y, t.pose.z]));
}

fn slam_travel(t: &Track, out: &mut Vec<Command>) {
    let mut position = [t.pose.x, t.pose.y, t.pose.z];
    let start = |i| t.frame_start(i);
    if let Travel::ToFrame { dx, frame } = t.stage.travel {
        let from = t
            .motion
            .markers
            .iter()
            .find(|m| m.tag == "moveX")
            .map_or(0., |m| start(m.frame as usize));
        let u = ((t.elapsed - from) / (start(frame) - from).max(1.)).clamp(0., 1.);
        position[0] = t.from.x + f64::from(t.pose.dir) * (dx * u).round();
        position[1] = t.from.y + t.stage.dy * u;
    }
    // C03/C09/C25: the opening jump has moveZ +9/+10/+5/+2/-26.
    // Anchor the descent to the measured hit. The marker on the next
    // frame already permits grounded shortcuts (K09-YRH336).
    let vertical = t.motion.markers.iter().filter(|m| m.tag == "moveZ");
    if let Some(first) = vertical.clone().next()
        && let Some(fall) = vertical
            .clone()
            .find(|m| m.values.get(2).is_some_and(|z| *z < 0.))
    {
        let begin = start(first.frame as usize);
        let end = start(fall.frame as usize);
        let peak = t
            .stage
            .cues
            .iter()
            .find_map(|(when, op)| match (when, op) {
                (When::Time(at), Command::Install(_)) if *at > begin => Some(*at),
                _ => None,
            })
            .unwrap_or(end);
        let ground = start(fall.frame as usize + 1);
        let elapsed = if t.elapsed < peak {
            begin + (t.elapsed - begin) * (end - begin) / (peak - begin).max(1.)
        } else {
            // The jump peaks on contact. The actor has to cover the
            // remaining descent by the next ANI frame even if contact
            // falls a few ms after the authored moveZ pivot.
            end + (t.elapsed - peak) * (ground - end) / (ground - peak).max(1.)
        };
        let dz = vertical
            .map(|m| {
                let i = m.frame as usize;
                let u = ((elapsed - start(i)) / (start(i + 1) - start(i)).max(1.)).clamp(0., 1.);
                m.values.get(2).copied().unwrap_or_default() * u
            })
            .sum::<f64>();
        position[2] = t.from.z + dz.round();
    }
    out.push(Command::Position(position));
}

fn active_window(w: &World, t: &Track) -> Option<(&'static str, f64)> {
    if t.variant() != 2 {
        return None;
    }
    Some(match (t.skill(), t.stage.name.as_str()) {
        (308, STORM) | (311, FINISH) => return None,
        // K143/K144: the countdown starts on the opening action. Hit
        // stop and recovery consume the same ten seconds as idle time.
        (308, _) => (STORM, t.start + STORM_WINDOW - w.now()),
        // K153B/K155: 8066.5/8062.4 ms from the first visible indicator,
        // including the 60 ms impact freeze. K156 resets the interval on R2.
        (311, stage) => {
            let next = if stage == SECOND { FINISH } else { SECOND };
            (next, field(record(t.request().key), 4) - t.elapsed)
        }
        _ => return None,
    })
}

fn chain(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    if s == Signal::Enter {
        if t.skill() == 308 {
            out.push(Command::RemoveBuff(STORM));
        } else {
            out.extend([Command::RemoveBuff(SECOND), Command::RemoveBuff(FINISH)]);
        }
        return;
    }
    let Some((next, window)) = active_window(w, t) else {
        return;
    };
    if window <= 0. {
        return;
    }
    match s {
        Signal::Button("A") => out.push(Command::Local(QUEUED, 1.)),
        Signal::Interrupt
            if t.conclusion == Some(super::cancel::RECOVERY) && w.cooldown(t.skill()) > 0. =>
        {
            // A paid punch that reached its recovery marker is complete.
            // Only the requested new shortcut casts during this hand-off.
            out.push(Command::Buff(next, window));
        }
        Signal::Exit if w.cooldown(t.skill()) > 0. => {
            if t.value(QUEUED) > 0. {
                match follow_up(w, t.request(), t.rate, next) {
                    Ok(plan) => out.push(Command::FollowUp(Box::new(plan))),
                    Err(reason) => out.push(Command::Refuse(reason)),
                }
            } else {
                out.push(Command::Buff(next, window));
            }
        }
        _ => {}
    }
}
