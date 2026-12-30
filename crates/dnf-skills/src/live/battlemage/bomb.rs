//! Timer Bomb sticks to the victim. Its clock continues across the
//! caster's recovery, and only hits on that victim shorten the fuse.
use super::*;

const BOMB: &str = "mageTimeBomb";
const LIMIT: f64 = 4500.;

pub(super) fn prepare(p: &mut Plan) -> Result<(), &'static str> {
    let [palm] = p.stages.as_mut_slice() else {
        return Err("invalidRule");
    };
    palm.duration = Some(270.);
    // The imported window stops after four pulses. None of those
    // objects should be created unconditionally, especially on a miss.
    palm.cues.retain(|(_, op)| {
        !matches!(op, Command::Timeline(timer) if timer.name=="liveTail")
            && !matches!(op, Command::Effect(fx) if fx.name.ends_with("timerbombfront_02.ani"))
    });
    for (when, op) in &mut palm.cues {
        if let Command::Install(hit) = op {
            *when = When::Frame(2);
            hit.open = 0.;
            hit.close = 150.;
            hit.pause = Some(65.);
        }
    }
    Ok(())
}

pub(super) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    if let Signal::Contact(i) = s {
        if t.skill() == 127 {
            store_chasers(w, t, 1, out);
            if t.origin.entity == 0 {
                out.push(Command::Mark {
                    target: i,
                    name: BOMB,
                    stacks: 0,
                    until: w.now() + LIMIT,
                    expire_key: "",
                });
                out.push(
                    Stage::timer(BOMB, LIMIT)
                        .enter(Command::Local("bombTarget", i as f64))
                        .timeline(),
                );
            }
        } else if let Some(&(n, until, ..)) = w.targets()[i].marks.get(BOMB) {
            out.push(Command::Mark {
                target: i,
                name: BOMB,
                stacks: n + 1,
                until,
                expire_key: "",
            });
        }
    }
    if t.stage.name != BOMB || !matches!(s, Signal::Update) {
        return;
    }
    let i = t.value("bombTarget") as usize;
    let Some(&(stacks, ..)) = w.targets()[i]
        .marks
        .get(BOMB)
        .filter(|m| m.1 == t.start + LIMIT)
    else {
        out.push(Command::Finish);
        return;
    };
    let n = t.value("bombTicks") as usize;
    // Seven evenly spaced pulses followed by the explosion on the next update.
    if n < 7 && t.elapsed + 300. * f64::from(stacks) < 4000. * (n + 1) as f64 / 7. + 4. {
        return;
    }
    // The relay is born at the caster, but its strike follows the victim.
    let mut hit = Strike::new(-1, "").pause(0.);
    hit.direct = Some(i);
    out.push(
        Spawn::new(30582, "")
            .from(w.actor().pose)
            .hide()
            .life(12.)
            .strike(hit)
            .into(),
    );
    if n == 7 {
        let mut fx = Effect::new("character/mage/effect/animation/timerbomb/explosion_00.ani")
            .rate(1.)
            .at(0., 0., 78.);
        fx.life = Some(962.);
        out.extend([
            Command::EffectAt(w.targets()[i].pose, fx),
            Command::Dispel(i, BOMB),
            Command::Finish,
        ]);
    } else {
        out.push(Command::Local("bombTicks", (n + 1) as f64));
    }
}
