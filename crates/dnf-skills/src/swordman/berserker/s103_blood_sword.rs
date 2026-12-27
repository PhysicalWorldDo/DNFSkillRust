//! Blood Sword. A thrust can pay its contact cost without writing damage.
//! The delayed explosion is a separate entity with a fresh collision list.
use crate::profile::*;
use dnf_sim::{
    rule::*,
    world::{Track, World},
};

const SWORD_EXPLOSION: &str =
    "character/swordman/effect/animation/bloodsword/bloodsword_swordexplosion01.ani";

fn glide(speed: f64, accel: f64, ms: f64, rate: f64) -> f64 {
    let t = (ms.max(0.) / 1000.).min(-speed / accel);
    (speed + 0.5 * accel * t) * t * rate
}
fn backward(w: &World) -> bool {
    w.x_axis() == -w.actor().pose.dir
}

pub(super) fn plan(w: &World, r: Request) -> Vec<Stage> {
    let src = record(r.key);
    let mut make = Stage::new(103)
        .named("凝剑")
        .rate(field(src, 4) / 100.)
        .enter(Command::Local("attackRate", rate(w, r.key)))
        .enter(Command::Local("still", backward(w) as u8 as f64));
    if r.variant == 2 {
        make = make.enter(Command::Hp(-((w.actor().hp as f64 * 0.03).trunc() as i64)));
    }
    let charge = Stage::new(104)
        .named("突刺")
        .strike(Strike::new(70, "").pause(0.));
    let explode = Stage::new(180).named("爆炸").rate(1.);
    // Only the ordinary greatsword has a measured short update sequence.
    // Preserve recorded clocks and already fine-grained playback.
    if r.variant == 0
        && w.actor().weapon == "heavy"
        && !w.custom_steps()
        && w.base_step() >= charge.contact_interval
    {
        vec![make, charge, explode]
    } else {
        vec![make.whole(), charge.whole(), explode.whole()]
    }
}

fn explosion(w: &World, t: &Track, hit: bool, previous: bool, out: &mut Vec<Command>) {
    if t.value("exploded") > 0. {
        return;
    }
    let v = t.variant();
    let src = record(t.request().key);
    let sliced = t.stage.contact_interval > 0.;
    let p = if !previous {
        w.actor().pose
    } else if sliced {
        t.previous
    } else {
        w.tick_origin()
    };
    let x = field(src, 2);
    let z = field(src, 3);
    if v == 2 {
        let center = p.x + p.dir as f64 * x;
        for (i, target) in w.targets().iter().enumerate() {
            let q = target.pose;
            if (q.x - center).abs() <= 300. && (q.y - p.y).abs() <= 150. {
                out.push(Command::MoveTarget(i, [center, p.y, q.z]));
            }
        }
    }
    let offset = (p.x - w.actor().pose.x) * p.dir as f64;
    let obj = Spawn::new(20066, "attack")
        .motion(usize::from(v == 2))
        .at(x + offset, 1., z)
        .scale([1., 1.5, 1.2][v as usize])
        .map_hit(|h| h.pause(100.));
    let obj = if sliced {
        obj
    } else {
        obj.next_update()
            .delay(if hit { w.base_step() } else { 0. })
    };
    out.extend([Command::Local("exploded", 1.), obj.into()]);
}

fn release(w: &World, t: &Track, out: &mut Vec<Command>) {
    if t.value("releasing") == 0. && t.elapsed >= t.motion.clock.duration_ms {
        out.push(Command::Local("releasing", 1.));
        // Release on the first update strictly after the final pose.
        let limit = if t.stage.contact_interval > 0. {
            t.elapsed.next_up()
        } else {
            t.elapsed + w.next_world_update() - w.now()
        };
        out.push(Command::Limit(limit));
    }
}
pub(super) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    let k = t.request().key;
    let d = |i| field(record(k), i);
    let v = t.variant();
    if t.object.is_some() {
        match s {
            Signal::Contact(_) if v == 2 && t.count == 1 => out.push(Command::Hp(1000)),
            Signal::Exit if v == 1 && t.count == 0 => out.push(Command::Cooldown(103, d(23))),
            _ => {}
        }
        return;
    }
    let still = t.value("still") > 0.;
    let contact = t.value("connected") > 0.;
    let at = |x: f64| {
        Command::Position([
            t.from.x + t.from.dir as f64 * (x + 0.5).floor(),
            t.from.y,
            0.,
        ])
    };
    match (t.index, s) {
        (0, Signal::Travel) if t.elapsed >= t.frame_start(15) && t.value("switched") == 0. => {
            out.extend([
                Command::Local("switched", 1.),
                Command::Retime(15, t.value("attackRate")),
            ]);
        }
        (0, Signal::Exit) if v == 0 => {
            // The ordinary transition creates dust once at the outgoing rate.
            // Charge frame zero then creates a second independent draw.
            out.extend(
                w.library()
                    .draws("character/swordman/animation/bloodswordcharge.ani", 0)
                    .into_iter()
                    .map(Command::Effect),
            );
        }
        (1, Signal::Enter) => {
            if backward(w) {
                out.push(Command::Local("still", 1.));
            }
        }
        (1, Signal::Travel) if contact => out.push(Command::HoldPose),
        (1, Signal::Travel) if !still && t.stage.contact_interval > 0. => {
            // Integrate from the ANI boundary even if a slice straddles it.
            // The next slide starts at the transferred integer pose.
            if t.elapsed >= t.frame_start(5) {
                out.push(at(glide(d(0), d(1), t.elapsed - t.frame_start(5), t.rate)));
            }
        }
        (1, Signal::Travel) if !still && t.elapsed - w.dt() >= t.frame_start(5) => {
            let from = if t.value("movingFrom") > 0. {
                t.value("movingFrom")
            } else {
                t.elapsed - w.dt()
            };
            let dist = glide(d(0), d(1), t.elapsed - from, t.rate);
            out.extend([
                Command::Local("movingFrom", from),
                Command::Local("distance", dist),
                at(dist),
            ]);
        }
        (1, Signal::Frame(f))
            if t.motion
                .markers
                .iter()
                .any(|m| m.frame == f && m.tag == "create no hit explosion") =>
        {
            explosion(w, t, false, true, out);
        }
        (1, Signal::Contact(_)) if !contact => {
            out.push(Command::Local("connected", 1.));
            // At F6 the client submits on first contact, registers 20066
            // after the recheck (Exit), then hits on the following slice.
            if t.stage.contact_interval == 0. {
                explosion(w, t, true, false, out);
            }
        }
        (1, Signal::Update) => {
            if contact {
                if t.frame == 6 {
                    out.push(Command::Recheck);
                }
                out.push(Command::Next);
            } else if v == 1 && t.frame >= 6 {
                out.push(Command::Next);
            } else {
                release(w, t, out);
            }
        }
        (1, Signal::Exit) => {
            if !contact && v != 1 {
                out.push(Command::StopAfter);
            } else {
                explosion(w, t, false, false, out);
                if v == 0 {
                    // The native transition registers one draw at the thrust
                    // rate before the explosion ANI adds its own 100% draw.
                    out.push(
                        Effect::new(SWORD_EXPLOSION)
                            .at(0., 1., 0.)
                            .rate(t.rate)
                            .into(),
                    );
                }
            }
        }
        (2, Signal::Travel) if !still => {
            let dist = t.value("distance");
            out.push(at(dist - dist.round() + glide(d(10), d(11), t.elapsed, 1.)));
        }
        (2, Signal::Update) => release(w, t, out),
        _ => {}
    }
}
