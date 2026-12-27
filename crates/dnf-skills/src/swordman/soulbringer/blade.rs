use super::*;
use crate::common::area::strongest;
const DASH: &str = "newghoststepslashbodyeffectb_00";

pub(crate) fn input(w: &World, key: &str) -> Option<InputAction> {
    let r = w.selection();
    match (r.key.id, key) {
        (60, "linked") => {
            linked(w, if r.variant == 1 { 111 } else { 5 }, Some(0)).map(InputAction::Cast)
        }
        (82, "A") => summon::switch_kalla(w),
        (240, "A") => super::phantoms::finish(w),
        (267, "A") if r.variant != 2 => swamp::trigger(w),
        _ => None,
    }
}
fn sweep(r: Request, air: bool) -> Spawn {
    Spawn::new(20026, "")
        .at(0., 1., 0.)
        .scale(if r.variant == 1 { 1.3 } else { 1. })
        .motion(air as usize)
        .strike(Strike::new("", "").pause(0.))
}
pub(super) fn plan(w: &World, r: Request) -> Result<Vec<Stage>, &'static str> {
    let m = record(r.key);
    let data = |i| field(m, i);
    let v = r.variant;
    let p = w.actor().pose;
    let air = p.z > 0.;
    Ok(match r.key.id {
        60 => {
            if !w.has("keiga") {
                return Err("需要残影之凯贾");
            }
            if air && v != 2 {
                return Err("仅 VP2 可在空中使用");
            }
            vec![
                Stage::new(19).rate(1.).on(
                    When::Marker("Create Dash Effect"),
                    Effect::new(DASH).rate(1.).behind().attach(),
                ),
                Stage::new(20)
                    .rate(1.)
                    .invincible()
                    .hit(20, "")
                    .enter(sweep(r, air))
                    .enter(Command::Move([data(0), 0., -p.z])),
            ]
        }
        96 => {
            // VP1 still installs 107, but the search object owns the cut.
            let mut cut = Strike::new(107, "cut");
            cut.closed = v == 1;
            vec![Stage::new(178).strike(cut)]
        }
        264 => {
            let target = if v == 2 {
                Some(strongest(w, data(16)).ok_or("前方缺少魂刃目标")?)
            } else {
                None
            };
            let dx = if let Some(i) = target {
                (w.targets()[i].pose.x - p.x) * p.dir as f64 - 110.
            } else if w.y_axis() > 0 {
                -100.
            } else if w.x_axis() != 0 {
                110.
            } else {
                0.
            };
            let mut stages = vec![];
            if !air && v != 1 {
                stages.push(Stage::new(171));
                stages.push(Stage::new(172).enter(Command::Move([dx, 0., 165.])));
            }
            let mut slash = Stage::new(173);
            if let Some(i) = target {
                slash = slash.enter(Command::Local("marked", i as f64 + 1.));
            }
            stages.push(slash);
            stages
        }
        _ => return Err("unknown"),
    })
}
fn bind(w: &World, t: &Track, i: usize, ops: &mut Vec<Command>) {
    let key = t.request().key;
    let Some(motion) = w
        .library()
        .object_motion(109117183, 0)
        .and_then(|p| w.library().motion(key, p, 1.))
    else {
        return;
    };
    let release = motion
        .markers
        .iter()
        .find(|m| m.tag == "release hold")
        .map_or(motion.clock.duration_ms, |m| {
            motion.frame_start(m.frame as usize)
        });
    let mut end = Spawn::new(109117183, "")
        .from(w.targets()[i].pose)
        .at(0., 0., 50.)
        .on(
            When::Marker("attack explosion"),
            Spawn::new(30582, "attack")
                .strike(Strike::new(-1, "attack").pause(10.))
                // Resolve on the first update before the object exit check.
                // Only a successful contact ends it early. A lost lock times out.
                .on(When::Time(0.), Command::Recheck)
                .on(When::Contact, Command::Finish)
                .life(65.)
                .hide()
                .lock(i),
        );
    end.face = Some(1);
    ops.push(end.into());
    if learned(w, 244) > 0 && learned(w, 41) > 0 {
        ops.push(Command::Status(
            i,
            "bremen",
            field(record(key.profession().skill(41)), 4),
        ));
    }
    ops.push(Command::Status(i, "immobile", release));
}
fn abyss_explosion(w: &World, t: &Track, out: &mut Vec<Command>) {
    let i = t.value("victim") as usize;
    let Some(target) = w.targets().get(i) else {
        return;
    };
    if w.actor().hp <= 0 || target.hp <= 0 || target.mode == "immune" {
        return;
    }
    let mut flash = Effect::new("slashofhell_boom_dodge").at(0., 1., 111.);
    flash.target = Some(i);
    out.push(flash.into());

    // 30582 registers at the caster. Only its direct hit and the flash
    // refer to the original victim, even after the blade has retired.
    let mut hit = Strike::new(-1, "boom").pause(20.);
    hit.direct = Some(i);
    out.push(
        Spawn::new(30582, "")
            .strike(hit)
            .on(When::Time(0.), Command::Recheck)
            .on(When::Contact, Command::Finish)
            .life(65.)
            .hide()
            .into(),
    );
}
fn abyss(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    let r = t.request();
    let m = record(r.key);
    match (t.object, s) {
        (None, Signal::Frame(0)) => {
            // The actor submits a second pair of casting layers in addition
            // to the two automatic draws. Both pairs inherit the motion rate.
            for layer in w.library().draws(&t.motion.clock.path, 0) {
                if layer.name.ends_with("/slashofhell_casting_2.ani")
                    || layer.name.ends_with("/slashofhell_casting_3.ani")
                {
                    out.push(layer.into());
                }
            }
        }
        (None, Signal::Frame(f)) => {
            if let Some(a) = t.marker(f, "create blade") {
                if r.variant == 1 {
                    let mut search = Spawn::new(109129019, "cut");
                    if let Some(i) = strongest(w, field(m, 13)) {
                        search = search.from(w.targets()[i].pose);
                    } else {
                        search = search.x(100.);
                    }
                    out.push(
                        search
                            .on(When::Enter, Effect::new("slashofhellvpbottom_00").depth(-3))
                            .into(),
                    );
                } else {
                    let x = a.first().copied().unwrap_or(0.);
                    out.push(Spawn::new(25792, "sword").x(x).into());
                }
            }
        }
        (Some(25792), Signal::Update) => {
            let period = field(m, 5);
            if t.elapsed >= t.value("last") + period {
                out.extend([Command::Local("last", t.elapsed), Command::Clear]);
                for (i, _) in w.targets().iter().enumerate() {
                    if t.contacts(i) >= row(m, r.level, 8) as u32 {
                        out.push(Command::Remember(i));
                    }
                }
            }
        }
        (None | Some(109129019), Signal::Contact(i))
            if t.contacts(i) == 1 && w.targets()[i].hp > 0 =>
        {
            // Each victim reads column 2 in its first cut resolution.
            // Neither of 25792's sword hits restarts the binding.
            let duration = row(m, r.level, 2);
            out.push(Command::Status(i, "overpower", duration));
            out.push(
                Stage::timer("slashOfHell", duration)
                    .enter(Command::Local("victim", i as f64))
                    .timeline(),
            );
        }
        // Register on the closest update to expiry. The direct hit runs
        // on the object's first update, independently of the actor clock.
        (None, Signal::Update)
            if t.stage.name == "slashOfHell" && t.limit - t.elapsed <= w.dt() * 0.5 =>
        {
            out.push(Command::Finish);
        }
        (None, Signal::Exit) if t.stage.name == "slashOfHell" => abyss_explosion(w, t, out),
        (None, Signal::Exit)
            if t.origin.entity == 0
                && t.stage.motion == "178"
                && t.conclusion.is_none()
                && matches!(r.variant, 0 | 2) =>
        {
            // The camera returns from the body exit, not the delayed blast.
            out.push(Command::Set("slashOfHellReturnAt", w.now()));
            out.push(Command::Set("slashOfHellFacing", f64::from(t.from.dir)));
        }
        _ => {}
    }
}
fn blade(w: &World, r: Request, i: usize, at: dnf_sim::Pose, part: usize) -> Spawn {
    let dy = [0., 1., -1.][part % 3] * field(record(r.key), 14);
    let mut spawn = Spawn::new(109129017, "").from(at).at(0., dy, 0.);
    spawn.stage.cues.extend([
        (When::Enter, Command::Local("victim", i as f64)),
        (When::Enter, Command::Local("part", part as f64)),
        (When::Enter, Command::Local("anchorY", at.y)),
        (When::Enter, Command::Local("delay", w.base_step())),
    ]);
    spawn
}
fn possess(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    let r = t.request();
    match (t.object, s) {
        (None, Signal::Frame(f)) if t.marker(f, "CreateBladeOfGhostKing").is_some() => {
            if let Some(i) = (t.value("marked") as usize).checked_sub(1) {
                let target = &w.targets()[i];
                if target.hp > 0 {
                    let mut pos = target.pose;
                    pos.z += (target.hurt()[5] * 0.7).trunc();
                    pos.dir = t.pose.dir;
                    out.push(blade(w, r, i, pos, 0).into());
                }
            } else {
                let mut crack = Spawn::new(26399, 1)
                    .at(0., 0., -t.pose.z)
                    .scale(if r.variant == 1 { 1.15 } else { 1. });
                if let Some(path) = w.library().object_attack(26399, 1) {
                    crack = crack.on(When::Frame(10), Command::Install(Strike::new(path, 2)));
                }
                out.push(crack.into());
            }
        }
        (None, Signal::Exit) if t.stage.motion == "173" && t.pose.z > 0. => {
            let mut prep = r;
            prep.key.id = 0;
            let h = t.pose.z;
            let fall = Stage::new("jump")
                .ms((h / 700.).sqrt() * 1000. + 50.)
                .named("落地")
                .enter(Command::Move([0., 0., h]))
                .travel(Travel::Fall(h));
            let mut plan = Plan::new(prep, "落地", 1., vec![fall]);
            plan.free = true;
            out.push(Command::FollowUp(Box::new(plan)));
        }
        (Some(26399), Signal::Contact(i)) if r.variant == 1 => {
            out.push(Command::Status(i, "overpower", field(record(r.key), 12)))
        }
        (Some(109129017), Signal::Clock)
            if t.frame >= 0 && w.now() - t.start >= t.value("delay") && t.value("fired") == 0. =>
        {
            let i = t.value("victim") as usize;
            if w.targets()[i].hp == 0 {
                return;
            }
            out.push(Command::Local("fired", 1.));
            out.push(
                Spawn::new(30582, 1)
                    .strike(Strike::new(-1, 1).pause(10.))
                    .hide()
                    .lock(i)
                    .life(65.)
                    .into(),
            );
            let n = t.value("part") as usize + 1;
            if n < multi(w, r, "attack1").0 as usize {
                let mut at = t.from;
                at.y = t.value("anchorY");
                out.push(blade(w, r, i, at, n).into());
            }
        }
        (Some(30582), Signal::Contact(i)) if !w.targets()[i].statuses.contains_key("ghostMark") => {
            out.push(Command::Status(i, "ghostMark", field(record(r.key), 19)));
        }
        _ => {}
    }
}
pub(super) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    match (t.skill(), t.object, s) {
        (111, None, Signal::Button("A"))
            if w.selection().key.id == 60 && w.selection().variant == 1 =>
        {
            let mut r = w.selection();
            r.linked = true;
            out.push(Command::Parallel(
                r,
                vec![
                    Effect::new(DASH)
                        .behind()
                        .rate(1.)
                        .at(field(record(r.key), 0), 0., 0.)
                        .into(),
                    sweep(r, false).into(),
                ],
            ));
        }
        (60, Some(20026), Signal::Contact(i)) => bind(w, t, i, out),
        (60, Some(30582), Signal::Contact(i)) if t.variant() == 1 => flame::shadow(w, t, i, 1, out),
        (96, _, _) => abyss(w, t, s, out),
        (264, _, _) => possess(w, t, s, out),
        _ => {}
    }
}
