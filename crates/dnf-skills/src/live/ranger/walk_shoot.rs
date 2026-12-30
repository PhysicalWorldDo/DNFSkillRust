//! Moving Shot. Input schedules the two hands, but each bullet samples
//! the moving muzzle and facing when it actually leaves the gun.
use super::*;

const CAPACITY: u32 = 45;
const FLASH: &str = "character/gunner/effect/animation/reducerevolverdelayup.ani";

fn aim(w: &World, t: &Track, age: f64, out: &mut Vec<Command>) {
    let x = w.x_axis();
    let y = w.y_axis();
    let left = t.value("recoil");
    let hand = left > 0. && (150.0..350.).contains(&(age - left));
    let name = match (hand, x == 0 && y == 0, x * t.pose.dir < 0) {
        (false, true, _) => "character/gunner/animation/walkshootreadystay.ani",
        (false, false, false) => "character/gunner/animation/walkshootreadyfront.ani",
        (false, false, true) => "character/gunner/animation/walkshootreadyback.ani",
        (true, true, _) => "character/gunner/animation/walkshootleftstay.ani",
        (true, false, false) => "character/gunner/animation/walkshootleftfront.ani",
        (true, false, true) => "character/gunner/animation/walkshootleftback.ani",
    };
    if name != t.stage.motion {
        out.extend([
            Command::ObjectMotion(name.into(), 2.812),
            Command::Limit(5250.),
        ]);
    } else {
        if x != 0 || y != 0 {
            out.push(Command::LoopClip);
        }
        // The idle samples are still armed when the capture ends.
        if t.elapsed >= t.limit {
            out.push(Command::Extend(5250.));
        }
    }
}

fn revolver(w: &World, t: &Track, second: bool, out: &mut Vec<Command>) {
    let [pierce, angle] = w.effect_samples::<2>();
    let mut strike = Strike::new(
        "passiveobject/character/gunner/attackinfo/bulletrevolver.atk",
        "",
    )
    .area([-12., -16., -36., 25., 32., 40.])
    .pause(20.);
    if pierce < 0.3 {
        strike.on_hit.push(Command::Finish);
    }
    let speed = if t.variant() == 2 { 1350. } else { 900. };
    let a = (angle - 0.5) * 0.35;
    let moving = w.x_axis() != 0 || w.y_axis() != 0;
    let (y, z) = match (second, moving) {
        (true, true) => (-2., 113.),
        (true, false) => (-2., 117.),
        (false, true) => (1., 117.),
        (false, false) => (1., 120.),
    };
    let mut b = Spawn::new(22001, "")
        .path("passiveobject/character/gunner/animation/bulletpistol.ani")
        .at(80., y, z)
        .life(500.)
        .strike(strike);
    b.velocity = [speed * a.cos(), 0., speed * a.sin()];
    out.extend([
        Effect::new(FLASH).at(80., y, z).rate(1.).depth(1).into(),
        b.into(),
        Command::ConsumeSamples(2),
    ]);
}

fn automatic(round: u32, age: f64, out: &mut Vec<Command>) {
    if age < f64::from(round) * 50. {
        return;
    }
    if round > 0 {
        out.push(
            Effect::new(FLASH)
                .at(75., 1., 130.)
                .rate(1.)
                .depth(1)
                .into(),
        );
    }
    if round >= CAPACITY {
        out.push(Command::Finish);
        return;
    }
    // VP1 is stationary. Its eight expanding ANI boxes determine range.
    let shot = Spawn::new(109128844, "")
        .path("passiveobject/character/gunner/animation/walkshoot/walkshootvpbullet01.ani")
        .at(75., 1., 130.)
        .life(280.)
        .rate(1.704)
        .frame_boxes()
        .strike(Strike::new(-1, "").pause(0.));
    out.extend([shot.into(), Command::Local("shots", f64::from(round + 1))]);
}

pub(super) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    let age = w.now() - t.start;
    let auto = t.variant() == 1;
    match s {
        Signal::Travel => {
            let x = w.x_axis();
            if x != 0 && age <= w.dt() + 1e-6 {
                out.push(Command::Face(x));
            }
            out.push(Command::Position([
                t.pose.x + x as f64 * w.dt() * 0.404,
                t.pose.y + w.y_axis() as f64 * w.dt() * 0.328,
                0.,
            ]));
        }
        Signal::Button("linked" | "Z") => out.push(Command::Face(-t.pose.dir)),
        Signal::Button("jump") if age > 0. => out.push(Command::Next),
        Signal::Button("jump" | "X") if age == 0. || auto => {
            out.push(Command::Local("startupInput", 1.))
        }
        Signal::Button("X") if t.value("pending") == 0. => {
            out.extend([
                Command::Local("pending", 2.),
                Command::Local("due", age + 50.),
            ]);
        }
        Signal::Update => {
            aim(w, t, age, out);
            let round = t.value("shots") as u32;
            if auto {
                automatic(round, age, out);
            } else if t.value("pending") > 0. && age >= t.value("due") {
                let second = t.value("pending") == 1.;
                revolver(w, t, second, out);
                if !second {
                    out.push(Command::Local("recoil", age));
                }
                out.extend([
                    Command::Local("pending", t.value("pending") - 1.),
                    Command::Local("due", t.value("due") + 50.),
                    Command::Local("shots", f64::from(round + 1)),
                ]);
                if round + 1 >= CAPACITY {
                    out.push(Command::Finish);
                }
            }
        }
        _ => {}
    }
}
