//! Female infighter. The CN preset uses a fixed target. Extra button presses
//! and movable targets use the continuation clips and markers in the client.
mod ardere;
pub(crate) mod basic;
mod cancel;
mod combination;
pub(crate) mod damage;
pub(crate) mod foundation;
mod grab;
pub(super) mod hurricane;
pub(crate) mod passive;
mod sound;
pub(crate) mod split;
pub(crate) mod tension;
mod weaving;

use super::{Command, Effect, Plan, Signal, Stage, Strike, Track, Travel, When, World};
pub(crate) use combination::input;

const BODY: &str = "character/priest/atanimation/at";
const FATAL_GRIP_X: f64 = 60.;
const FX: &str = "character/priest/effect/animation/at";
const ATTACK: &str = "character/priest/atattackinfo/";

pub(super) fn prepare(w: &World, plan: &mut Plan) -> Result<(), &'static str> {
    prepare_stages(w, plan)?;
    plan.interrupt |= basic::can_cancel(w, plan.request.key.id);
    cancel::prepare(w, plan);
    damage::bind(w, plan);
    passive::adjust_cost(w, plan);
    plan.cooldown_voice = Some(sound::cooldown(w));
    Ok(())
}

fn prepare_stages(w: &World, plan: &mut Plan) -> Result<(), &'static str> {
    let forward = w.x_axis() == w.actor().pose.dir;
    match plan.request.key.id {
        287 | 290 | 292 | 294 | 297 | 298 | 301 | 307 => foundation::prepare(w, plan)?,
        288 => weaving::prepare(w, plan),
        291 => grab::prepare(plan),
        293 => ducking_step(plan)?,
        295 => {
            // Retain the last pose of each sweep through its hand-off.
            // Their ATK pauses are paid only by connected swings.
            for stage in &mut plan.stages {
                use_attack_pause(stage);
                stage.last_pose = true;
            }
            plan.stages.push(
                Stage::new(format!("{BODY}sideknuckle03_body.ani"))
                    .rate(1.65)
                    .manual_media()
                    .frame(
                        3,
                        Command::Install(Strike::new(
                            format!("{ATTACK}sideknuckleattack3.atk"),
                            "",
                        )),
                    ),
            );
        }
        300 => {
            for stage in &mut plan.stages {
                use_attack_pause(stage);
            }
        }
        302 if plan.request.variant != 2 => hurricane::prepare(plan),
        303 => hollow_back(w, plan, forward)?,
        304 => {
            // The straight's 294 ms animation and 150 ms stop each
            // straddle a 4 ms input tick. Run the last phase at collision
            // precision so neither gets rounded up by an extra half tick.
            // Keep the prior two phases and the buffered handoff intact.
            let straight = plan.stages.get_mut(2).ok_or("invalidRule")?;
            straight.contact_interval = straight.contact_interval.min(4.);
        }
        305 => combination::cannon(w, plan, forward)?,
        308 | 309 | 311 => split::prepare(w, plan)?,
        312 => {
            // Only the neutral route has a separate miss recovery. The
            // aggressive route always executes its three distinct motions.
            if plan.stages.len() >= 3 {
                let recovery = plan.stages.get(3).and_then(|s| s.duration);
                // The lift and the miss recovery are two lengths of the same
                // ANI. Keep its clock when the down strike touched but the
                // smaller lift box could not establish a hold.
                let windup = plan
                    .stages
                    .get(2)
                    .and_then(|s| {
                        s.cues.iter().find_map(|(_, c)| match c {
                            Command::Install(a) => Some(a.open),
                            _ => None,
                        })
                    })
                    .ok_or("invalidRule")?;
                let lift = plan.stages.get_mut(1).ok_or("invalidRule")?;
                // WORM266x00: VP1 holds the fixture at the lift too.
                // Its first-slam attraction is a separate operation.
                lift.cues
                    .push((When::Enter, Command::Local("fatalWindupMs", windup)));
                if plan.request.variant == 0
                    && let Some(recovery) = recovery
                {
                    lift.cues
                        .push((When::Enter, Command::Local("fatalMissMs", recovery)));
                }
            }
            if plan.request.variant == 1 {
                for stage in &mut plan.stages {
                    stage.reduction = 0.50;
                }
            }
            if forward {
                // moveX/stopMoveX in fatalimpact1 and fatalimpactvp02.
                let first = plan.stages.first_mut().ok_or("invalidRule")?;
                first.travel = Travel::ToFrame {
                    dx: 350.,
                    frame: if plan.request.variant == 2 { 2 } else { 1 },
                };
            }
        }
        313 => ardere::prepare(w, plan)?,
        315 => {
            // C04/MISS52 and C53/MISS51: the three copied costumes
            // advance on the incoming body rate (six 50 ms cels in
            // ~250/244 ms). Neither the streaks nor the ACT shockwave
            // take that rate. The cast's own release comes afterwards.
            let body = plan.stages.first_mut().ok_or("invalidRule")?;
            let speed = tension::accel_echo_rate(w, body.rate.unwrap_or(plan.rate));
            for (_, cue) in &mut body.cues {
                if let Command::Effect(effect) = cue
                    && effect
                        .name
                        .starts_with("character/priest/atanimation/atacceldrivespectrum")
                {
                    effect.rate = Some(speed);
                }
            }
        }
        _ => return Ok(()),
    }
    for stage in &plan.stages {
        w.library()
            .motion(plan.request.key, &stage.motion, stage.rate.unwrap_or(1.))
            .ok_or("missingMotion")?;
    }
    Ok(())
}

// While the dash is low the body ANI has no damage box. The next
// motion turns once, restores the hurtbox and uses the jab's ATK stop.
fn ducking_step(plan: &mut Plan) -> Result<(), &'static str> {
    let data = &crate::profile::record(plan.request.key).manifest["const"];
    let [dash, jab] = plan.stages.as_mut_slice() else {
        return Err("invalidRule");
    };
    dash.invincible = true;
    // The takeoff image keeps the original outfit under the white tint.
    // It disappears with the dash, even before the 160 ms fade would end.
    dash.bound_spectrum_mono = Some(false);
    dash.duration = Some(data[1].as_f64().ok_or("missingDuration")?);
    dash.travel = Travel::Ease(data[0].as_f64().ok_or("missingDistance")?);
    // The turning pose becomes visible before its first accepted contact.
    // BAG191 through GOB202 place that contact at 139–144 ms.
    jab.contact_on_pose = true;
    use_attack_pause(jab);
    Ok(())
}

fn use_attack_pause(stage: &mut Stage) {
    for (_, cue) in &mut stage.cues {
        if let Command::Install(strike) = cue {
            strike.pause = None;
        }
    }
}

fn hollow_back(w: &World, plan: &mut Plan, forward: bool) -> Result<(), &'static str> {
    let vp = plan.request.variant;
    if vp == 2 {
        for stage in &mut plan.stages {
            stage.invincible = true;
        }
    }
    // C01, C27, PRE62 and UI0x01 place the second hit at 433–441 ms.
    // Check the pose on the update after the impact marker. The dash
    // remains an immediate sweep. VP1 has no finishing pose.
    if let Some(finish) = plan.stages.get_mut(2) {
        finish.contact_on_pose = true;
    }
    let dash = plan.stages.get_mut(1).ok_or("invalidRule")?;
    let Travel::Linear(mut dx) = dash.travel else {
        return Err("invalidRule");
    };
    if vp == 2 && forward {
        let skill = crate::profile::record(plan.request.key);
        dx = crate::profile::field(skill, 1);
    }
    // MISS30/37/42: the nameplate moves the whole 240/360/168 px
    // between two consecutive frames. The dash box covers the path
    // from the departure point, even at the edge of the room.
    let pose = w.actor().pose;
    let facing = f64::from(pose.dir);
    let end = dnf_sim::world::edge(pose.x + dx * facing);
    let distance = (end - pose.x) * facing;
    // Stay delegates movement to the live phase's original linear
    // table. Rebase the destination and keep a zero-distance track.
    dash.travel = Travel::Linear(0.);
    dash.cues
        .insert(0, (When::Enter, Command::Move([distance, 0., 0.])));
    dash.cues.insert(1, (When::Enter, Command::Rebase));
    for (_, cmd) in &mut dash.cues {
        if let Command::Install(strike) = cmd {
            let area = strike.box6.as_mut().ok_or("invalidRule")?;
            area[0] -= distance / dash.scale;
        }
    }
    Ok(())
}

pub(crate) fn init(w: &World) -> Vec<Command> {
    let mut out = tension::init(w);
    passive::prepare_spirit(w, &mut out);
    out
}

fn clock_bonus(w: &World, t: &Track) -> f64 {
    let bonus = tension::speed_bonus(w, t) + passive::spirit_speed(w, t);
    bonus + (1. + bonus) * (hurricane::speed_bonus(t) + split::speed_bonus(t))
}

pub(super) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    basic::event(w, t, s, out);
    if t.skill() == 0 {
        return;
    }
    tension::event(w, t, s, out);
    sound::event(w, t, s, out);
    // Only the actor's current frame can provide this armor. In particular
    // a detached awakening and a lingering shockwave do not protect a new
    // action. A release buff is a separate source of armor.
    if let Signal::Frame(frame) = s
        && t.object.is_none()
        && matches!(
            t.skill(),
            287 | 297 | 300..=305 | 308 | 309 | 311 | 312 | 315 | 316
        )
    {
        let armored =
            w.library().frame_damage_type(&t.motion.clock.path, frame) == Some("SUPERARMOR");
        if armored != t.stage.armor {
            out.push(Command::Armor(armored));
        }
    }
    if let Signal::Contact(i) = s {
        damage::contact(w, t, i, out);
    }
    if t.skill() == 286 && matches!(s, Signal::Frame(_)) {
        damage::one_two_wave(t, out);
    }
    if s == Signal::Clock && t.freeze <= 0. && t.skill() != 299 {
        // Keep the actor, cues and attack windows on one clock. The buff
        // and the extra Hurricane Roll inputs can both affect this step.
        let bonus = clock_bonus(w, t);
        if bonus != 0. {
            out.push(Command::ClockAt(t.elapsed + bonus * w.dt()));
        }
    }
    let front = |x: f64, z| [t.pose.x + f64::from(t.pose.dir) * x, t.pose.y, z];
    match (t.skill(), t.index, s) {
        (288, _, _) if t.object.is_none() => weaving::event(w, t, s, out),
        (287 | 290 | 292 | 294 | 297 | 298 | 301 | 307, _, _) if t.object.is_none() => {
            foundation::event(w, t, s, out)
        }
        (291, _, _) if t.object.is_none() => grab::event(w, t, s, out),
        // K212/K214: forward is sampled again at the uppercut. Releasing
        // the key during the swing does not interrupt the authored slide.
        (295, 0 | 2, Signal::Enter) => out.push(Command::Local(
            "sideForward",
            f64::from(w.x_axis() == t.pose.dir),
        )),
        (295, 0 | 2, Signal::Travel) if t.value("sideForward") != 0. => {
            // Both velocity/acceleration pairs come from SideKnuckle.skl.
            // Use the actor clock so that the impact pauses displacement.
            let dx = basic::braking(t, 295, t.index, (t.elapsed + w.dt()) / 1000.);
            out.push(basic::position(t, dx.round()));
        }
        (295, 0, Signal::Contact(i)) if w.targets()[i].grabbable() => {
            out.push(Command::PullTarget(i, front(74., 0.)));
        }
        // K207–K214: only a fresh press after the drag starts can cut to
        // the uppercut. In K212 the first uppercut pose follows the press
        // even while the target is still stopped on swing two.
        (295, 1, Signal::Button("A")) if t.elapsed > 0. => out.extend([
            Command::Local("sideKnuckleUpper", 1.),
            Command::Pause(0.),
            Command::Next,
        ]),
        (295, 0 | 1, Signal::Button("A")) => out.push(Command::Local("sideKnuckleUpper", 0.)),
        (295, 1, Signal::Exit) if t.value("sideKnuckleUpper") == 0. => out.push(Command::StopAfter),
        (299, 0, Signal::Frame(frame))
            if t.motion
                .markers
                .iter()
                .any(|m| m.frame == frame && m.tag == "apply buff") =>
        {
            passive::apply_spirit(w, out);
        }
        // MassPistol.skl and BAG219: the short step is on the opening
        // punch. Only contact branches to B, whose ATK pauses the recoil.
        (300, 0, Signal::Frame(frame)) if t.marker(frame, "noInputMove1").is_some() => {
            let step = crate::profile::record(t.request().key).manifest["const"][0]
                .as_f64()
                .unwrap_or(0.);
            out.extend([basic::position(t, step), Command::Rebase]);
        }
        (300, 1, Signal::Travel) => {
            let seconds = (t.elapsed + w.dt()) / 1000.;
            let dx = basic::braking(t, 300, 2, seconds);
            out.push(basic::position(t, dx.round()));
        }
        // K08a-YG1100: after the third punch the player can move on
        // before the flash, voice and independent finish object appear.
        (315, 0, Signal::Interrupt) if t.conclusion == Some(cancel::RECOVERY) => {
            out.push(Command::DetachMotion {
                speed: 1. + clock_bonus(w, t),
            });
        }
        (302, _, _) => hurricane::event(w, t, s, out),
        (304 | 305, _, _) => combination::event(w, t, s, out),
        (308 | 309 | 311, _, _) => split::event(w, t, s, out),
        (312, 1, Signal::Update)
            if t.value("fatalMissMs") > 0. && t.count == 0 && t.elapsed >= t.limit =>
        {
            out.extend([Command::Limit(t.value("fatalMissMs")), Command::StopAfter]);
        }
        (312, 1, Signal::Contact(i))
            if t.value("fatalWindupMs") > 0.
                && (w.targets()[i].can_hold_in_place() || w.targets()[i].grabbable()) =>
        {
            // NEAR128 and NEAR129 converge from different starting positions
            // to the same point until the uppercut. Retain the remaining
            // windup, not a fixed hold starting on the first strike.
            let pause = t.table.as_ref().and_then(|table| table.pause).unwrap_or(0.);
            let ms = (t.limit - t.elapsed).max(0.) + pause + t.value("fatalWindupMs");
            out.push(Command::Status(i, "grab", ms));
            if w.targets()[i].grabbable() {
                out.push(Command::MoveTarget(i, front(FATAL_GRIP_X, 40.)));
            }
        }
        (312, 1 | 2, Signal::Interrupt) if t.value("fatalWindupMs") > 0. => {
            for (i, victim) in w.targets().iter().enumerate() {
                if victim.statuses.contains_key("grab")
                    && victim
                        .last_contact
                        .is_some_and(|(_, r)| r.key == t.request().key)
                {
                    out.push(Command::Release(i));
                }
            }
        }
        (312, 0, Signal::Contact(i)) if t.variant() == 1 && w.targets()[i].grabbable() => {
            // createAttraction +110 marks the effect centre. GOB272/273
            // place the victim on the ground at the lift's grip point.
            out.push(Command::PullTarget(i, front(FATAL_GRIP_X, 0.)));
        }
        _ => {}
    }
}
