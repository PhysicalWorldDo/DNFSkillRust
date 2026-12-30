//! Black Hole keeps the same entity for all installations. The opening,
//! suction and explosion have separate clocks. Contact pauses only this hole.
use super::*;
use dnf_sim::control::overlaps;

const DIR: &str = "passiveobject/character/mage/animation/nighthollow";
const ATK: &str = "passiveobject/character/mage/attackinfo/";
const LOOP: &str = "holeSuction";
const FINISH: &str = "holeExplosion";

pub(super) fn prepare(w: &World, p: &mut Plan) {
    if p.request.variant != 2
        && let Some(hole) = w.objects().iter().map(|o| &o.track).find(|t| {
            t.stage.name == "nightHollow"
                && t.variant() == p.request.variant
                && t.value(LOOP) > 0.
                && t.value(FINISH) == 0.
        })
    {
        // A second skill request detonates the existing hole. No new
        // casting action, resource payment or cooldown is generated.
        p.free = true;
        p.cost = Cost::default();
        p.stages.clear();
        p.autonomous
            .push(Command::Object(hole.origin.entity, explode(false)));
        return;
    }
    for (_, op) in p.stages.iter_mut().flat_map(|stage| &mut stage.cues) {
        if let Command::Spawn(u) = op
            && matches!(u.id, 26415 | 109129026)
        {
            u.stage.name = "nightHollow".into();
        }
    }
}

fn explode(vp2: bool) -> Vec<Command> {
    let (motion, attack, stop) = if vp2 {
        (
            "vp/vpblackholeboom_00",
            "nighthollowvpexplosionpotential",
            30.,
        )
    } else {
        (
            "elementalpotential/nighthollow2_exp_dodge",
            "elementalpotentialnighthollowexp",
            20.,
        )
    };
    let mut hit = Strike::new(format!("{ATK}{attack}.atk"), "").pause(stop);
    hit.stagger = Some(1.);
    vec![
        Command::Local(FINISH, 1.),
        Command::ObjectMotion(format!("{DIR}/{motion}.ani"), 1.),
        Command::Install(hit),
    ]
}

fn pulse() -> Command {
    let mut hit = Strike::new(format!("{ATK}elementalpotentialnighthollow.atk"), "").pause(20.);
    hit.stagger = Some(0.2);
    Command::Install(hit)
}

pub(super) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    if t.value(FINISH) > 0. {
        if t.variant() == 1
            && let Signal::Contact(i) = s
        {
            out.extend([
                Command::Status(i, "blind", 5000.),
                Command::Status(i, "slow", 5000.),
            ]);
        }
        return;
    }
    if s != Signal::Update {
        return;
    }
    if t.variant() == 2 {
        hold(w, t, out);
        return;
    }
    if t.value(LOOP) == 0. {
        if t.elapsed >= 600. {
            out.extend([
                Command::Local(LOOP, t.active_ms),
                Command::ObjectMotion(
                    format!("{DIR}/elementalpotential/nighthollow2_loop_dodge.ani"),
                    1.,
                ),
                pulse(),
                Command::Local("holePulses", 1.),
            ]);
        }
        return;
    }
    let age = t.active_ms - t.value(LOOP);
    let (interval, duration) = if t.variant() == 1 {
        (82., 1260.)
    } else {
        (151.5, 2260.)
    };
    if age >= duration {
        out.extend(explode(false));
        return;
    }
    if t.elapsed >= t.limit {
        out.push(Command::LoopClip);
    }
    let n = t.value("holePulses");
    if n < 15. && age >= n * interval {
        out.extend([pulse(), Command::Local("holePulses", n + 1.)]);
    }
    // Use the lower, uncharged level-table endpoints. A locked bag
    // remains stationary even if it overlaps the gathering range.
    for (i, b) in w.targets().iter().enumerate() {
        if b.fixed || b.hp <= 0 || b.control_immune || b.mode == "immune" {
            continue;
        }
        let dx = t.pose.x - b.pose.x;
        let dy = t.pose.y - b.pose.y;
        let dist = dx.hypot(dy);
        if dist > 0. && dist <= 344. * t.scale {
            let fraction = (174. * t.scale * w.dt() * 0.001 / dist).min(1.);
            out.push(Command::PullTarget(
                i,
                [b.pose.x + dx * fraction, b.pose.y + dy * fraction, b.pose.z],
            ));
        }
    }
}

fn hold(w: &World, t: &Track, out: &mut Vec<Command>) {
    // VP2 only checks control here. The explosion is its first damage.
    let age = w.now() - t.start;
    if age >= 790. {
        out.extend(explode(true));
        return;
    }
    if age >= 300. && t.value("holeHold") == 0. {
        out.extend([
            Command::Local("holeHold", 1.),
            Command::ObjectMotion(format!("{DIR}/vp/vpblackholehold_06.ani"), 1.),
            Command::Limit(500.),
        ]);
    }
    let Some(frame) = t.motion.clock.frames.get(t.frame as usize) else {
        return;
    };
    let p = t.pose;
    let origin = VolumeOrigin::new(p.x, p.y, p.z, p.dir);
    for (i, b) in w.targets().iter().enumerate() {
        if t.targets.contains(&i) || b.hp <= 0 || b.mode == "immune" {
            continue;
        }
        let q = b.pose;
        let hurt = bounds(b.hurt(), VolumeOrigin::new(q.x, q.y, q.z, 1));
        if frame
            .attack_boxes
            .iter()
            .any(|v| overlaps(bounds(v.map(f64::from), origin), hurt))
        {
            out.extend([
                Command::Remember(i),
                Command::Status(i, "overpower", 790. - age),
            ]);
        }
    }
}
