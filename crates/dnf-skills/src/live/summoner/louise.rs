//! Louise's first attack sequence in Dominion Ring. The local VP
//! replaces the ice needles, never the ring's other summons.
use super::*;
const FIREBALL: u32 = 30360;
const LIGHTNING: u32 = 109086981;
const FX: &str = "passiveobject/common/animation/";

fn place(t: &Track, q: Pose, dir: i32, mut child: Spawn) -> Command {
    child.face = Some(dir * t.pose.dir);
    child
        .at(
            (q.x - t.pose.x) * f64::from(dir),
            q.y - t.pose.y,
            q.z - t.pose.z,
        )
        .into()
}

pub(super) fn attack(w: &World, t: &Track, out: &mut Vec<Command>) {
    let n = t.value("action") as usize;
    let dark = t.variant() == 2;
    let Some(&due) = [
        2015.,
        2995.,
        if dark { 3028. } else { 3015. },
        3800.,
        4608.,
        4804.,
    ]
    .get(n) else {
        return;
    };
    if wait::elapsed(w, t) < due + t.value("waited") {
        return;
    }
    let p = formation(w, t);
    let mut q = if matches!(n, 2 | 5) {
        Pose {
            x: t.value("aimX"),
            y: t.value("aimY"),
            z: 0.,
            ..p
        }
    } else {
        let Some(target) = w.targets().iter().find(|b| {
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
        if wait::elapsed(w, t) - due - t.value("waited") > w.base_step() {
            out.push(Command::Local("waited", wait::elapsed(w, t) - due));
        }
        Pose {
            z: 0.,
            ..target.pose
        }
    };
    let dir = if q.x < p.x { -1 } else { 1 };
    out.push(Command::Local("action", (n + 1) as f64));
    match n {
        0 | 3 => {
            out.push(Command::Local("aimX", q.x));
            out.push(Command::Local("aimY", q.y));
            let kind = if n == 0 {
                "magictargetwarning"
            } else {
                "magictargetwarningterrible"
            };
            let warning = Spawn::new(48012, "")
                .path(format!("{FX}{kind}.ani"))
                .life(1004.);
            out.push(place(t, q, dir, warning));
        }
        1 | 4 => {
            // Louise walks toward the bag. Fireball origins are measured
            // from her initial landing, not from the victim.
            q.x = p.x + f64::from(dir) * if n == 1 { 88. } else { 141. };
            q.y = p.y;
            q.z = 83.;
            let body = Strike::contact_only().area([-89.6, -29.12, -44.8, 134.4, 58.24, 89.6]);
            let mut fire = Spawn::new(FIREBALL, "").hide().life(1000.).strike(body);
            fire.velocity = [400., 0., 0.];
            out.push(place(t, q, dir, fire));
        }
        2 if dark => {
            let hit = Strike::contact_only()
                .area([-196., -75., -50., 393., 150., 239.])
                .window(204., 454.);
            out.push(place(
                t,
                q,
                dir,
                Spawn::new(LIGHTNING, "").hide().life(1060.).strike(hit),
            ));
        }
        2 => needles(t, q, dir, false, out),
        _ => {
            // Only the beginning of the field is present in the capture.
            out.push(place(t, q, dir, Spawn::new(30554, "").hide().life(190.)));
        }
    }
}

pub(super) fn needles(t: &Track, q: Pose, dir: i32, retiring: bool, out: &mut Vec<Command>) {
    // The group itself is the last of five independent attacks. Its
    // repeated checks outlive the summoner in both dismissal traces.
    for id in 30364..=30368 {
        let mut needle = Spawn::new(id, "")
            .hide()
            .life(if id == 30364 { 2000. } else { 1097. })
            .strike(Strike::contact_only());
        if retiring && id == 30364 {
            needle = needle.life(8300.);
            for at in [2050., 4105., 6160., 8215.] {
                needle = needle.on(When::Time(at), Command::Install(Strike::contact_only()));
            }
        }
        out.push(place(t, q, dir, needle));
    }
}

pub(super) fn projectile(w: &World, t: &Track, out: &mut Vec<Command>) {
    match t.object {
        Some(FIREBALL) if t.count > 0 => {
            // Flight only registers contact. The explosion owns the strike.
            out.push(
                Spawn::new(30361, "")
                    .path(format!("{FX}fireexplosion.ani"))
                    .life(405.)
                    .strike(Strike::contact_only().area([-65., -40., -50., 130., 80., 100.]))
                    .into(),
            );
            out.push(Command::Finish);
        }
        Some(LIGHTNING) if t.count > 0 && t.value("shocked") == 0. => {
            out.push(Command::Local("shocked", 1.));
            for i in 0..w.targets().len() {
                if t.contacts(i) == 0 {
                    continue;
                }
                for pulse in 0..4 {
                    let shock = Spawn::new(30582, "")
                        .hide()
                        .life(10.)
                        .strike(Strike::contact_only())
                        .lock(i);
                    out.push(Command::Schedule(
                        w.now() + 500. * f64::from(pulse),
                        vec![shock.into()],
                    ));
                }
            }
        }
        Some(id @ 30364..=30368) => {
            let p = t.pose;
            let origin = VolumeOrigin::new(p.x, p.y, p.z, p.dir);
            let frame = ((w.now() - t.start) / 80.) as u32;
            if let Some(b) = needle_box(id, frame) {
                out.push(Command::Fields(vec![bounds(b, origin)]));
            }
        }
        _ => {}
    }
}

// Local frame boxes. The final box persists until each needle retires.
// No alternate mage animation is substituted for the missing Louise clips.
fn needle_box(id: u32, f: u32) -> Option<[f64; 6]> {
    Some(match (id, f) {
        (30364, 13..) => [-21., -14., -6., 42., 26., 93.],
        (30365, 4) => [-100., 23., 113., 37., 20., 55.],
        (30365, 5) => [-90., 18., 92., 40., 20., 57.],
        (30365, 6) => [-67., 5., 57., 35., 20., 52.],
        (30365, 7..) => [-33., -1., 0., 32., 20., 56.],
        (30366, 9) => [-35., -10., 134., 25., 20., 45.],
        (30366, 10..) => [-17., -10., 21., 20., 20., 75.],
        (30367, 5) => [31., 11., 113., 29., 20., 57.],
        (30367, 6) => [28., 1., 96., 28., 20., 68.],
        (30367, 7) => [16., -4., 45., 20., 20., 61.],
        (30367, 8..) => [8., -10., -7., 25., 20., 54.],
        (30368, 9) => [88., -75., 116., 30., 20., 45.],
        (30368, 10) => [56., -53., 76., 33., 20., 44.],
        (30368, 11..) => [-14., -37., 4., 38., 20., 43.],
        _ => return None,
    })
}
