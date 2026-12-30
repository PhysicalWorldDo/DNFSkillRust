//! Black Roses. A short cast places an independent, stationary squad.
use super::*;
const DIR: &str = "passiveobject/character/gunner/animation/blackrose";
const ATK: &str = "passiveobject/character/gunner/attackinfo/blackrosebullet";

pub(super) fn prepare(plan: &mut Plan) -> Result<(), &'static str> {
    let [cast] = plan.stages.as_mut_slice() else {
        return Err("invalidRule");
    };
    // Preserve the actor's rose. The imported tail ends in the first volley.
    cast.cues
        .retain(|(_, op)| !matches!(op, Command::Spawn(_) | Command::Timeline(_)));
    cast.cues
        .push((When::Time(267.), Command::Trigger("blackRoses")));
    Ok(())
}

fn layer(name: &str, speed: f64, depth: i32, ms: f64) -> Effect {
    let mut fx = Effect::new(format!("{DIR}{name}.ani"))
        .rate(speed)
        .depth(depth)
        .attach();
    fx.life = Some(ms);
    fx
}

fn deploy(w: &World, origin: Pose, out: &mut Vec<Command>) {
    let x = 20. * f64::from(w.x_axis() * origin.dir);
    let y = 12. * f64::from(w.y_axis());
    out.push(
        Spawn::new(22229, "")
            .at(50. + x, y, 0.)
            .hide()
            .life(7340.)
            .into(),
    );
    // The order of arrivals varies even on repeated neutral casts.
    for (i, (class, dx, dy)) in [
        ("shotgun", -50., 0.),
        ("rifle1", -150., -10.),
        ("rifle2", -200., 10.),
        ("grenade", -250., 0.),
    ]
    .into_iter()
    .enumerate()
    {
        let order = if w.seed() % 2 == 0 { i } else { 3 - i };
        let at = 520. + 200. * order as f64;
        let mut unit = Spawn::new(22230 + i as u32, "")
            .at(dx + x, dy + y, 0.)
            .hide()
            .life(7344.)
            .on(
                When::Time(at),
                layer(&format!("{class}appear"), 1., 1, 1400. - at),
            )
            .on(When::Time(at), layer("effect_appear", 1., 2, 750.))
            .on(When::Time(1400.), layer("effectcount1", 1., 10, 5000.))
            .on(When::Time(1400.), layer("effectcount2", 1., 10, 5000.));
        let rifle = matches!(i, 1 | 2);
        let (rounds, interval, fire) = if rifle {
            (45, 111.25, 20.)
        } else {
            (8, 630., 180.)
        };
        for j in 0..rounds {
            let start = 1400. + interval * j as f64;
            let action = layer(
                &format!("{class}attack"),
                2.,
                1,
                interval.min(6400. - start),
            );
            unit = unit
                .on(When::Time(start), action)
                .on(When::Time(start + fire), Command::Trigger("roseShot"));
        }
        unit = unit
            .on(
                When::Time(6400.),
                layer(&format!("{class}disappear"), 1., 1, 940.),
            )
            .on(When::Time(6400.), layer("effect_disappear", 1., 2, 750.));
        out.push(unit.into());
    }
}

fn strike(name: &str, pause: f64, stagger: f64) -> Strike {
    let mut s = Strike::new(format!("{ATK}{name}.atk"), "").pause(pause);
    s.stagger = Some(stagger);
    s
}

fn shoot(w: &World, t: &Track, out: &mut Vec<Command>) {
    let shell = match t.object {
        Some(22230) => Spawn::new(22234, "")
            .path(format!("{DIR}bulletshotgun.ani"))
            .at(43., 0., 63.)
            .life(285.)
            .strike(strike("shotgun", 40., 1.3).window(0., 220.)),
        Some(22231 | 22232) => {
            let mut bullet = Spawn::new(22235, "")
                .path(format!("{DIR}bulletrifle1.ani"))
                .at(62., 0., 92.)
                .life(500.)
                .strike(strike("rifle", 10., 0.7).area([0., -25., -100., 40., 50., 200.]));
            // Only the first rifle spreads vertically and in depth.
            let i = (t.value("round") as usize + w.seed() as usize) % 4;
            bullet.velocity = if t.object == Some(22231) {
                [
                    [762., 18., -134.],
                    [771., -16., 42.],
                    [758., 46., 25.],
                    [768., -34., 85.],
                ][i]
            } else {
                [780., 0., 0.]
            };
            out.push(Command::Local("round", t.value("round") + 1.));
            bullet
        }
        Some(22233) => Spawn::new(22236, "")
            .path(format!("{DIR}bulletgrenade.ani"))
            .at(47., 0., 68.)
            .life(610.)
            .strike(Strike::contact_only().area([-6., -18., -15., 24., 36., 30.])),
        _ => return,
    };
    out.push(shell.into());
}

fn grenade(t: &Track, out: &mut Vec<Command>) {
    if t.stage.motion.ends_with("bomb1.ani") {
        let p = t.previous;
        out.push(Command::Position([p.x, p.y, p.z]));
        return;
    }
    let ms = t.elapsed;
    let x = t.from.x + f64::from(t.pose.dir) * (ms * 0.68).min(400.);
    let z = (68. + 0.18 * ms - 0.0005 * ms * ms).max(0.);
    out.push(Command::Position([x, t.from.y, z]));
    if t.count == 0 && ms < 589. {
        return;
    }
    let r = 178.571;
    out.extend([
        Command::ObjectMotion(format!("{DIR}bulletgrenadebomb1.ani"), 1.),
        Command::Limit(475.),
        layer("bulletgrenadebomb2", 1., 1, 475.).into(),
        Command::Install(strike("grenadebomb", 40., 1.).area([-r, -r, -r, 2. * r, 2. * r, 2. * r])),
    ]);
}

pub(super) fn event(w: &World, t: &Track, signal: Signal<'_>, out: &mut Vec<Command>) {
    match signal {
        Signal::Trigger("blackRoses") => deploy(w, t.pose, out),
        Signal::Trigger("roseShot") => shoot(w, t, out),
        Signal::Update if t.object == Some(22236) => grenade(t, out),
        _ => {}
    }
}
