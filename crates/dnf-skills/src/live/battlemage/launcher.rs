//! Chaser is a paid controller input. It takes over an existing orb
//! without replacing the caster's current animation or adding a projectile.
use super::*;

const RESIDENT: &str = "residentChaserFlight";
const MARK: &str = "character/mage/effect/animation/chaser/chasertargetstart_00.ani";

pub(in crate::live) fn prepare(
    w: &World,
    r: Request,
    s: &SkillRecord,
) -> Result<Plan, &'static str> {
    if r.level != s.level
        || r.variant != 0
        || r.linked
        || r.finish
        || w.actor().passives.get(&320) != Some(&r.level)
    {
        return Err("preset");
    }
    if w.active()
        .is_some_and(|t| matches!(t.skill(), 10 | 123 | 305 | 396))
        || (w.flag("liveChaser") && w.objects().iter().any(|o| o.track.object == Some(23003)))
    {
        return Err("chaserBusy");
    }
    let target = (w.var("chaserTarget") as usize)
        .checked_sub(1)
        .filter(|&i| {
            w.targets().get(i).is_some_and(|v| v.hp > 0) && w.now() <= w.var("chaserUntil")
        })
        .ok_or("chaserTarget")?;
    let mut plan = Plan::new(r, &s.name, 1., vec![]);
    plan.parallel = true;
    plan.cost = Cost {
        mp: lerp_pair(&s.cost, r.level, s.maximum).unwrap_or_default(),
        cooldown: 500.,
        charges: 1,
        ..Default::default()
    };
    let ops = &mut plan.autonomous;
    if w.flag("liveChaser") {
        ops.extend([
            Command::Set("liveChaser", 0.),
            Command::Set("spentResident", 1.),
        ]);
    }
    let start;
    if resident(w) {
        start = follow(w.actor().pose, 0, w.now());
        // This ball was present before the trial started. Transfer its
        // layer from idle rendering without another 25223 registration.
        let flight = Stage::timer(RESIDENT, 1372.)
            .enter(Command::Position([start.x, start.y, start.z]))
            .enter(Command::Rebase)
            .enter(Command::Local("flightTarget", target as f64))
            .enter(layer("attack_02", 404.).attach());
        ops.extend([Command::Set("spentResident", 1.), flight.timeline()]);
    } else {
        let orb = &w
            .objects()
            .iter()
            .find(|o| stored_chaser(&o.track))
            .ok_or("noChaser")?
            .track;
        start = orb.pose;
        ops.push(Command::Object(
            orb.origin.entity,
            vec![
                Command::Local("launched", 1.),
                Command::Local("firedAt", w.now()),
                Command::Local("flightTarget", target as f64),
                Command::Rebase,
                Command::ObjectMotion(
                    if orb.object == Some(presencia::ORB_ID) {
                        presencia::ATTACK.into()
                    } else {
                        format!("{ORB}attack_02.ani")
                    },
                    1.,
                ),
                Command::Limit(1372.),
            ],
        ));
    }
    let mut mark = Effect::new(MARK).at(0., 0., 111.).rate(1.);
    mark.life = Some(382.);
    ops.extend([
        Command::EffectAt(start, layer("spinsawstart_03", 244.)),
        Command::EffectAt(w.targets()[target].pose, mark),
    ]);
    Ok(plan)
}

fn layer(part: &str, ms: f64) -> Effect {
    let mut fx = Effect::new(format!("{ORB}{part}.ani")).rate(1.);
    fx.life = Some(ms);
    fx
}

fn flight(w: &World, t: &Track, out: &mut Vec<Command>) {
    let resident = t.stage.name == RESIDENT;
    let age = w.now()
        - if resident {
            t.start
        } else {
            t.value("firedAt")
        };
    if t.value("detonated") > 0. {
        return;
    }
    let i = t.value("flightTarget") as usize;
    let target = w.targets()[i].pose;
    let f = ((age - 100.) / 300.).clamp(0., 1.).powi(2);
    let p = t.from;
    let q = Pose {
        x: p.x + (target.x - p.x) * f,
        y: p.y + (target.y + 6. - p.y) * f,
        z: p.z + (target.z + 111. - p.z) * f,
        ..p
    };
    out.push(Command::Position([q.x, q.y, q.z]));
    if f < 1. {
        return;
    }
    out.push(Command::Local("detonated", 1.));
    if w.targets()[i].hp > 0 {
        out.push(Command::Targeted(i, Strike::new(-1, "").pause(0.)));
    }
    if resident {
        out.push(Command::EffectAt(q, layer("explosion_00", 966.)));
    } else {
        out.extend([
            Command::Rebase,
            Command::ObjectMotion(
                if t.object == Some(presencia::ORB_ID) {
                    presencia::BURST.into()
                } else {
                    format!("{ORB}explosion_00.ani")
                },
                1.,
            ),
            Command::Limit(966.),
        ]);
    }
}

pub(super) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) -> bool {
    if t.stage.name == RESIDENT || t.value("launched") > 0. {
        if s == Signal::Update {
            flight(w, t, out);
        }
        return true;
    }
    if stored_chaser(t) && s == Signal::Trigger("chaserLoop") {
        let motion = if t.object == Some(presencia::ORB_ID) {
            presencia::LOOP.into()
        } else {
            format!("{ORB}loop_02.ani")
        };
        out.push(Command::ObjectMotion(motion, 1.));
    }
    if let Signal::Contact(i) = s
        && !matches!(t.skill(), 10 | 123 | 305 | 320 | 396)
    {
        // A delayed request after a weapon hit at ~930 ms is accepted.
        out.extend([
            Command::Set("chaserTarget", (i + 1) as f64),
            Command::Set("chaserUntil", w.now() + 1000.),
        ]);
    }
    false
}
