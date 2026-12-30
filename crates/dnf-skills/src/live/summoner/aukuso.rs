//! Moonshaded Aukuso's first volley following placement by the ring.
use super::*;

const SPIT: u32 = 109072410;
const TRACKER: u32 = 109072415;
const ROOT: u32 = 109072405;
const BASE: &str = "passiveobject/monster/monsterlunaflower/spit/";

fn contact() -> Strike {
    let mut hit = Strike::new("", "").pause(0.);
    hit.contact_only = true;
    hit
}

pub(super) fn attack(w: &World, t: &Track, out: &mut Vec<Command>) {
    let n = t.value("volley") as usize;
    let due = match n {
        0 => w.now() - wait::elapsed(w, t) + 2173.,
        1 => t.value("lastAttack") + 681.,
        2 => t.value("lastAttack") + 1008.,
        _ => return,
    };
    if w.now() < due {
        return;
    }
    let p = formation(w, t);
    // Restrict acquisition to the observed lane and distance. Later roots
    // take a fresh ground position instead of following a moving victim.
    let Some((i, b)) = w.targets().iter().enumerate().find(|(_, b)| {
        let q = b.pose;
        let hurt = bounds(b.hurt(), VolumeOrigin::new(q.x, q.y, q.z, 1));
        b.hp > 0
            && b.mode != "immune"
            && (p.x - q.x).abs() <= 200.
            && (hurt[1]..=hurt[4]).contains(&p.y)
            && (hurt[2]..=hurt[5]).contains(&p.z)
    }) else {
        return;
    };
    let q = b.pose;
    let dir = if p.x > q.x { -1 } else { 1 };
    let mut child = if n == 0 {
        Spawn::new(SPIT, "")
            .path(format!("{BASE}summonauxoawakeningspit_sik.ani"))
            .at(
                130. + (p.x - t.pose.x) * f64::from(dir),
                p.y - t.pose.y,
                70. - t.pose.z,
            )
            .on(When::Enter, Command::Local("victim", i as f64))
            .life(845.)
    } else {
        // RootShort is absent from the embedded clips. Frames 2–6 have
        // a single collision window, including the measured 50 ms pause.
        let mut hit = contact().area([-50., -15., 0., 100., 30., 150.]);
        hit.open = 124.;
        hit.close = 475.;
        Spawn::new(ROOT, "")
            .at((q.x - t.pose.x) * f64::from(dir), q.y - t.pose.y, -t.pose.z)
            .hide()
            .life(957.)
            .strike(hit)
    };
    child.face = Some(dir * t.pose.dir);
    // Preserve the original cadence across fractional steps, but restart
    // from acquisition if we had to wait for a target.
    let at = if w.now() - due > w.base_step() {
        w.now()
    } else {
        due
    };
    out.push(Command::Local("lastAttack", at));
    out.push(Command::Local("volley", (n + 1) as f64));
    out.push(child.into());
}

pub(super) fn projectile(w: &World, t: &Track, out: &mut Vec<Command>) {
    let age = w.now() - t.start;
    let i = t.value("victim") as usize;
    let p = t.from;
    if t.object == Some(SPIT) {
        let u = (age / 205.).min(1.);
        let x = p.x + 180. * f64::from(p.dir) * u;
        out.push(Command::Position([
            x,
            p.y,
            if u < 1. { p.z - 90. * u } else { 0. },
        ]));
        if age >= 205. && t.value("splash") == 0. {
            out.push(Command::Local("splash", 1.));
            out.push(Command::ObjectMotion(
                format!("{BASE}summonauxoawakeningspit_boom.ani"),
                1.,
            ));
            out.push(Command::Limit(638.));
        }
        if age >= 210. && t.value("released") == 0. {
            out.push(Command::Local("released", 1.));
            let tracker = Spawn::new(TRACKER, "")
                .path(format!("{BASE}summonauxoawakeningspit_sikloop.ani"))
                .at(180., 0., -p.z)
                .scale(0.84)
                .life(2500.)
                .on(When::Enter, Command::Local("victim", i as f64));
            out.push(tracker.into());
        }
    } else if t.object == Some(TRACKER) {
        let Some(b) = w.targets().get(i).filter(|b| b.hp > 0) else {
            out.push(Command::Finish);
            return;
        };
        let q = b.pose;
        let dx = q.x - p.x;
        let dy = q.y - p.y;
        let mut arrived = t.value("arrived");
        if arrived == 0. {
            let u = (age * 1.05 / dx.hypot(dy).max(1.)).min(1.);
            out.push(Command::Face(if dx < 0. { -1 } else { 1 }));
            if u < 1. {
                out.push(Command::Position([p.x + dx * u, p.y + dy * u, 0.]));
                return;
            }
            arrived = w.now();
            out.push(Command::Local("arrived", arrived));
            // SikEnd was replaced before its first played frame.
            out.push(Command::ObjectMotion(
                format!("{BASE}hit/ready/summonauxoawakeningspit_damagestartfront.ani"),
                1.,
            ));
            out.push(Command::Limit(2007.));
        }
        out.push(Command::Position([q.x, q.y + 1., 0.]));
        let held = w.now() - arrived;
        if held >= 160. {
            // DamageLoopFront has no independent script yet.
            out.push(Command::Hide);
        }
        let n = t.value("pulses");
        if n < 6. && held >= 400. * n {
            out.push(Command::Local("pulses", n + 1.));
            out.push(
                Spawn::new(30582, "")
                    .hide()
                    .life(10.)
                    .strike(contact())
                    .lock(i)
                    .into(),
            );
        }
    }
}
