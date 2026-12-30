//! Leg Suplex carries the incoming jump through a failed grab.
use super::*;
use crate::fighter::jump::{GRAVITY, LIFT};

pub(in crate::live) fn prepare(w: &World, plan: &mut Plan) -> Result<(), &'static str> {
    let lead = w.active().ok_or("missingLead")?;
    let p = lead.pose;
    // The attempt grabs a target 65 px away, but not the stationary
    // 100 px jump. Only the cannon's second object resolves a hit.
    if let Some(i) = victim(w, lead, [-45., -25., -100., 90., 50., 190.]) {
        let target = w.targets()[i].pose;
        let dx = ((target.x - p.x) * p.dir as f64 - 20.).max(0.);
        let attempt = &mut plan.stages[0];
        attempt.travel = Travel::Linear(dx);
        attempt.arc = Some((0., 100.));
        attempt.dy = target.y + 1. - p.y;
        attempt
            .cues
            .push((When::Enter, Command::Local("grabVictim", i as f64)));
        return Ok(());
    }
    let attempt = Stage::new(&plan.stages[0].motion)
        .rate(plan.rate)
        .manual_media();
    let jump = plan.stages[2].motion.clone();
    fall(w, plan, attempt, &jump)
}

pub(super) fn fall(
    w: &World,
    plan: &mut Plan,
    attempt: Stage,
    jump: &str,
) -> Result<(), &'static str> {
    let lead = w.active().ok_or("missingLead")?;
    let p = lead.pose;
    let (speed, gravity) = if lead.stage.name == "airWalkJump" {
        (
            LIFT - GRAVITY * (w.now() - lead.start - 100.) / 1000.,
            GRAVITY,
        )
    } else if lead.skill() == 89 {
        // The cyclone finisher instead starts at Z=100, reaches about
        // 180 and lands after 910 ms. Keep that slower arc on a miss.
        // If the backstep is already falling, don't launch again.
        let elapsed = (lead.elapsed - 160.).max(0.) / 1000.;
        (450. - 1230. * elapsed, 1230.)
    } else {
        // A missed follow-up out of Death Cradle has no new lift.
        (0., GRAVITY)
    };
    let duration = 1000. * (speed + (speed * speed + 2. * gravity * p.z).sqrt()) / gravity;
    let mut attempt = attempt
        .named("legSuplexMiss")
        .ms(duration.min(500.))
        .enter(Command::Local("launchZ", p.z))
        .enter(Command::Local("launchV", speed))
        .enter(Command::Local("gravity", gravity))
        .enter(Command::Local("launchAt", w.now()));
    attempt.travel = Travel::Stay;
    let clock = w
        .library()
        .timed_motion(plan.request.key, jump, 1., None)
        .ok_or("missingMotion")?
        .clock;
    let mut stages = vec![attempt];
    for (frame, ms) in [(12, duration - 500.), (13, 101.)] {
        if ms <= 0. {
            continue;
        }
        let start = clock.frames.get(frame).ok_or("missingFrame")?.start_ms;
        let mut resume = Stage::new(jump)
            .rate(1.)
            .manual_media()
            .named("legSuplexMiss")
            .ms(start + ms);
        resume.start_frame = frame;
        stages.push(resume);
    }
    plan.stages = stages;
    Ok(())
}

pub(in crate::live) fn miss(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    if s != Signal::Travel {
        return;
    }
    let (x, z) = if t.stage.start_frame == 13 {
        (t.pose.x, 0.)
    } else {
        let sec = (w.now() - t.value("launchAt")) / 1000.;
        (
            t.pose.x + w.x_axis() as f64 * 0.216 * w.dt(),
            (t.value("launchZ") + (t.value("launchV") - 0.5 * t.value("gravity") * sec) * sec)
                .round()
                .max(0.),
        )
    };
    let y = if t.skill() == 116 && t.stage.start_frame != 13 {
        t.pose.y + w.y_axis() as f64 * 0.08 * w.dt()
    } else {
        t.pose.y
    };
    out.push(Command::Position([x, y, z]));
}
