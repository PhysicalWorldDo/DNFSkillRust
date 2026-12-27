//! Direct punch hits and shock waves have separate victim lists. The waves
//! inherit the exclusions from the punch, including contacts later in its frame.
use super::*;
use dnf_sim::Pose;

const FX: &str = "character/fighter/effect/animation/dashpunchex/dashpunchexnew";
fn heavy_fx(suffix: &str, follow: bool) -> Effect {
    let mut e = Effect::new(format!("{FX}{suffix}_00.ani")).rate(1.);
    e.follow = follow;
    e
}
fn silent(slot: u32, key: &str) -> Strike {
    let mut s = Strike::new(slot, key);
    s.sound = Some(String::new());
    s
}
pub(super) fn plan(w: &World, r: Request) -> Vec<Stage> {
    let m = record(r.key);
    let v = |i| row(m, r.level, i);
    match r.key.id {
        19 => {
            let rate = speed(w, v(1));
            if r.variant == 2 {
                return vec![
                    Stage::new(346)
                        .named("shout")
                        .whole()
                        .rate(rate)
                        .strike(silent(149, "")),
                ];
            }
            let mut s = Strike::new(10, 1);
            if r.variant == 1 {
                s.scale = 2.;
            }
            vec![
                Stage::new(20)
                    .whole()
                    .rate(rate)
                    .strike(s)
                    .enter(voice("FT_ONEINCH"))
                    .exit(Command::Move([1., 0., 0.])),
            ]
        }
        80 => {
            let mut hit = Strike::new(24, 1);
            hit.stagger = Some(v(5) / 1000.);
            vec![
                Stage::new(if learned(w, 122) > 0 { 301 } else { 61 })
                    .whole()
                    .strike(hit),
            ]
        }
        86 => vec![
            Stage::new(72)
                .named("leap")
                .whole()
                .enter(Command::Local("lateral", w.y_axis() as f64))
                .enter(Command::Local("originX", w.actor().pose.x))
                .enter(Command::Local("originY", w.actor().pose.y)),
            Stage::new(73)
                .named("smash")
                .whole()
                .enter(Command::Extend(v(2))),
        ],
        102 => {
            let double = r.variant == 2;
            let mut a = Stage::new(208).whole().named("focus");
            if double {
                a = a
                    .rate(speed(w, 0.) * (1. + field(m, 3)))
                    .enter(Command::Cooldown(80, 0.));
            }
            if w.has("concentration") {
                a = a
                    .enter(Command::Local("stacks", w.var("focus")))
                    .enter(Command::RemoveBuff("concentration"))
                    .enter(Command::Set("focus", 0.));
            }
            let mut b = Stage::new(209)
                .whole()
                .named("heavyPunch")
                .enter(heavy_fx("backa", double).behind());
            if r.variant != 1 {
                b = b.strike(silent(50, "attack1"));
            }
            vec![a, b]
        }
        _ => unreachable!(),
    }
}

fn slide_start(w: &World, t: &Track, out: &mut Vec<Command>) {
    let m = record(t.request().key);
    let v = |i| row(m, t.request().level, i);
    let forward = w.x_axis() * t.pose.dir;
    if forward >= 0 {
        let (speed, accel) = if forward == 0 {
            (field(m, 0), field(m, 1))
        } else {
            (v(1), v(2))
        };
        out.extend([Command::Local("vx", speed), Command::Local("ax", accel)]);
    }
    out.extend([
        Command::Local("lane", w.y_axis() as f64),
        Command::Local("moveStart", t.elapsed),
    ]);
}
fn slide(t: &Track, out: &mut Vec<Command>) {
    let m = record(t.request().key);
    let v = |i| row(m, t.request().level, i);
    let time = (t.elapsed - t.value("moveStart")) * 0.001;
    let (vx, ax) = (t.value("vx"), t.value("ax"));
    let (vy, ay) = (v(3), v(4));
    let tx = time.min(-vx / ax);
    let ty = time.min(-vy / ay);
    let x = if vx != 0. && t.value("stopped") == 0. {
        t.from.x
            + t.pose.dir as f64
                * ((vx * t.rate).trunc() * tx + 0.5 * (ax * t.rate).trunc() * tx * tx).round()
    } else {
        t.pose.x
    };
    let y = t.from.y + t.value("lane") * (t.rate * (vy * ty + 0.5 * ay * ty * ty)).round();
    out.push(Command::Position([x, y, t.pose.z]));
}
fn burst(t: &Track, out: &mut Vec<Command>) {
    if t.value("sent") != 0. {
        return;
    }
    let m = record(t.request().key);
    let full = t.variant() == 1;
    let x = field(m, 5);
    let z = field(m, 6);
    let mut wave = Spawn::new(26806, "attack1_sub").at(x, 1., z);
    if full {
        wave = wave.motion(1).scale(1.5);
    }
    out.extend([Command::Local("sent", 1.), wave.into()]);
    if full {
        out.push(Effect::new("passiveobject/character/fighter/animation/dashpunchex/dashpunchexvpnewbackb_00.ani")
            .at(x,1.,z).behind().rate(1.).scale(1.5).into());
    }
}
fn heavy(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    let double = t.variant() == 2;
    match s {
        Signal::Enter => slide_start(w, t, out),
        Signal::Update => slide(t, out),
        Signal::Frame(f) => {
            if t.marker(f, "create sub").is_some() && t.variant() == 1 {
                burst(t, out);
            }
            if let Some(v) = t.marker(f, "create effect")
                && t.value("sent") == 0.
            {
                let mut fx = heavy_fx("fronta", double);
                if !double && v.len() >= 3 {
                    fx = fx.at(v[0], v[1], v[2]);
                }
                out.push(fx.into());
            }
        }
        Signal::Contact(i) => {
            burst(t, out);
            if double {
                out.push(Command::Local("stopped", 1.));
                if w.targets()[i].grabbable() {
                    out.extend([
                        Command::Status(i, "grab", 1000.),
                        Command::Schedule(
                            w.now() + 1000.,
                            vec![Command::Launch(i, [400. * t.pose.dir as f64, 0., 200.])],
                        ),
                    ]);
                }
            }
            if t.value("stacks") > 0. {
                let [x, y, z] = t.impact;
                for j in 0..t.value("stacks") as u32 {
                    out.push(Spawn::new(109128461,1).path("passiveobject/character/fighter/animation/closepunch/closepunchstack.ani")
                        .source(linked(w,19,Some(2)).unwrap()).from(Pose{x,y,z,..t.pose}).delay(j as f64*w.dt()).into());
                }
                out.push(Command::Local("stacks", 0.));
            }
        }
        _ => {}
    }
}
fn inch(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    match s {
        Signal::Frame(2) if t.variant() == 2 => {
            let n = if w.has("concentration") {
                w.var("focus")
            } else {
                0.
            };
            out.extend([
                Command::Set("focus", (n + 1.).min(3.)),
                Command::Buff("concentration", 30000.),
            ]);
            for (side, depth) in [("front", 2), ("back", -2)] {
                out.push(Effect::new(format!("character/fighter/effect/animation/closepunch/vp/closepunchvpcasting{side}_00.ani")).rate(1.).depth(depth).into());
            }
        }
        Signal::Contact(i) if t.variant() == 2 => {
            if !w.targets()[i].fixed && w.targets()[i].mode != "armor" {
                out.push(Command::Status(i, "stun", 100.));
            }
        }
        Signal::Contact(_) if t.count == 1 => {
            let [x, y, z] = t.impact;
            let enhanced = t.variant() == 1;
            let p = Pose {
                x: x.floor(),
                y: y.floor() - 1.,
                z: z.ceil() - 1.,
                ..t.pose
            };
            let mut wave = Spawn::new(21009, "attack1_sub")
                .from(p)
                .x(field(record(t.request().key), 3))
                .path("passiveobject/character/fighter/animation/closepunch/closepunch02_04.ani")
                .scale(if enhanced { 1.7 } else { 1. });
            wave.stage.first_delay = Some(if enhanced { 153. } else { 510. });
            out.push(wave.into());
        }
        Signal::Exit if t.variant() == 1 && t.count == 0 => {
            out.push(Command::Cooldown(19, (t.start + 2000. - w.now()).max(0.)))
        }
        _ => {}
    }
}
fn leap(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    let r = t.request();
    let m = record(r.key);
    match s {
        Signal::Frame(f) if t.marker(f, "Jump").is_some() => {
            let d = t.limit - t.frame_start(f as usize);
            let up = (d * 0.5).trunc().max(1.);
            out.extend([
                Command::Local("launch", w.now()),
                Command::Local("up", up),
                Command::Local("down", (d - up).max(1.)),
            ]);
        }
        Signal::Frame(f) if t.marker(f, "Create Shock Wave").is_some() => {
            let v = t.marker(f, "Create Shock Wave").unwrap();
            let x = v.first().copied().unwrap_or_default();
            let y = v.get(1).copied().unwrap_or_default();
            let z = -t.pose.z;
            let size = field(m, 4) * row(m, r.level, 3) / 10000.;
            let layer = |suffix: &str, depth, size| {
                Effect::new(format!(
                    "passiveobject/character/fighter/animation/earthbreak/earthbreak{suffix}.ani"
                ))
                .at(x, y, z)
                .rate(1.)
                .depth(depth)
                .scale(size)
            };
            out.extend([
                layer("impactbottom_00", -3, 1.).into(),
                Spawn::new(109115275, 1)
                    .at(x, y, z)
                    .depth(-2)
                    .scale(size)
                    .map_hit(|mut s| {
                        s.launch = Some(row(m, r.level, 1));
                        s
                    })
                    .into(),
                layer("back_02", -1, size).into(),
                layer("impact_01", 1, size).into(),
            ]);
        }
        Signal::Update if t.value("up") > 0. => {
            let (up, down) = (t.value("up"), t.value("down"));
            let dt = w.now() - t.value("launch");
            let rise = dt < up;
            let u = if rise {
                dt / up
            } else if t.value("apex") == 0. {
                out.push(Command::Local("apex", w.now()));
                0.
            } else {
                ((w.now() - t.value("apex")) / down).min(1.)
            };
            let travel = |i| {
                let n = field(m, i);
                let mid = (n * up / (up + down)).trunc();
                if rise { mid * u } else { mid + (n - mid) * u }
            };
            out.push(Command::Position([
                (t.value("originX") + t.pose.dir as f64 * travel(0)).floor(),
                (t.value("originY") + t.value("lateral") * travel(2)).floor(),
                (field(m, 1) * if rise { u * (2. - u) } else { 1. - u * u }).trunc(),
            ]));
            if !rise && u >= 1. {
                out.push(Command::Local("up", 0.));
            }
        }
        _ => {}
    }
}
pub(super) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    if let Some(id) = t.object {
        if matches!(id, 21009 | 26806 | 109122683)
            && s == Signal::Update
            && let Some(a) = w.active().filter(|a| a.origin.cast == t.origin.cast)
        {
            for &i in &a.targets {
                out.push(Command::Remember(i));
            }
        }
        return;
    }
    match t.skill() {
        19 => inch(w, t, s, out),
        102 if t.index == 1 => heavy(w, t, s, out),
        86 => leap(w, t, s, out),
        80 => match s {
            Signal::Frame(f) if t.marker(f, "startMove").is_some() => slide_start(w, t, out),
            Signal::Update => slide(t, out),
            Signal::Contact(_) if t.count == 1 && learned(w, 122) > 0 => {
                let [x, y, z] = t.impact.map(f64::floor);
                out.push(
                    Spawn::new(109122683, "attack1_sub")
                        .from(Pose {
                            x,
                            y: y + 1.,
                            z,
                            ..t.pose
                        })
                        .into(),
                );
            }
            _ => {}
        },
        _ => {}
    }
}
