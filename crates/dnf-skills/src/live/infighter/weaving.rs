//! Weaving (288). Immunity belongs to a single dodge. It is independent
//! of attack speed and must go away on the same input that cancels it.
use super::{BODY, Command, Effect, FX, Plan, Signal, Track, World};
use crate::profile::{field, record};

const IMMUNITY: &str = "weavingImmunity";
const DX: &str = "weavingDX";
const DY: &str = "weavingDY";
const SLIDE_MS: &str = "weavingDuration";
const BUFFERED: &str = "weavingBuffered";
const STOPPED: &str = "weavingStopped";
const NEXT_A: &str = "infighterWeavingNextA";

// Stage zero is the first input. The only possible transition is to one of
// these poses, chosen when the controller reaches NextWeaving. Diagonals
// share a horizontal pose but retain both displacement components.
const POSES: [&str; 5] = ["a", "ducking", "sway", "a", "b"];

fn direction(w: &World) -> usize {
    match (w.x_axis() * w.actor().pose.dir, w.y_axis()) {
        (1, _) => 1,
        (-1, _) => 2,
        (_, -1) => 3,
        (_, 1) => 4,
        _ => 0,
    }
}

pub(super) fn prepare(w: &World, plan: &mut Plan) {
    let first = &mut plan.stages[0];
    first.invincible = true;
    let initial = direction(w);
    let pose = if initial == 0 && !w.flag(NEXT_A) {
        "b"
    } else {
        POSES[initial]
    };
    first.motion = format!("{BODY}weaving{pose}_body.ani");
    let template = first.clone();
    for (index, name) in POSES.into_iter().enumerate() {
        let mut next = template.clone();
        let name = if index == 0 && pose == "a" { "b" } else { name };
        next.motion = format!("{BODY}weaving{name}_body.ani");
        plan.stages.push(next);
    }
}

fn enter(w: &World, t: &Track, out: &mut Vec<Command>) {
    let skill = record(t.request().key);
    let dx = w.x_axis() * t.from.dir;
    let dy = w.y_axis();
    let stationary = dx == 0 && dy == 0;
    // skill/atpriest/Weaving.skl, PvE static data 0 (moving), 1 (stationary).
    out.extend([
        Command::Local(IMMUNITY, field(skill, usize::from(stationary))),
        Command::Local(BUFFERED, 0.),
        Command::Local(SLIDE_MS, 0.),
    ]);
    if stationary {
        // K254/K254L alternate B and A across turns. A queued second
        // weave counts only when we reach its own motion (K193/K199).
        out.push(Command::Set(
            NEXT_A,
            f64::from(t.motion.clock.path.ends_with("atweavingb_body.ani")),
        ));
        return;
    }
    let distance = |axis: usize| {
        skill.manifest["const"][axis]
            .as_f64()
            .expect("Weaving distance")
    };
    out.extend([
        Command::Local(DX, f64::from(dx) * distance(0)),
        Command::Local(DY, f64::from(dy) * distance(1)),
        Command::Local(SLIDE_MS, distance(2)),
    ]);
    let line = match (t.index != 0, dx, dy) {
        (true, 1, _) => "2ndmovespeedlineforward",
        (true, -1, _) => "2ndmovespeedlinebackward",
        (_, 1, _) => "speedlineducking",
        (_, -1, _) => "speedlinesway",
        (_, _, 1) => "speedlinedown",
        _ => "speedlineup",
    };
    let mut trail = Effect::new(format!("{FX}weaving/atweaving{line}.ani"));
    trail.follow = true;
    out.push(trail.into());
}

fn reached(t: &Track, tag: &str) -> bool {
    t.motion
        .markers
        .iter()
        .any(|m| m.tag == tag && t.frame >= m.frame)
}

pub(super) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    match s {
        Signal::Enter => enter(w, t, out),
        Signal::Button("jump") => {
            // The final Travel signal still samples the authored phase.
            // Anchor it at the stopped pose before ending this cast.
            out.extend([
                Command::Rebase,
                Command::Local(STOPPED, 1.),
                Command::Finish,
            ]);
        }
        Signal::Button("A") if t.index == 0 && reached(t, "startPreInput") => {
            out.push(Command::Local(BUFFERED, 1.));
        }
        Signal::Update if t.value(STOPPED) == 0. => {
            advance(w, t, out);
            if t.index == 0 && t.value(BUFFERED) != 0. && reached(t, "NextWeaving") {
                out.push(Command::Goto(1 + direction(w)));
            }
        }
        Signal::Exit if t.index != 0 || t.value(BUFFERED) == 0. => out.push(Command::StopAfter),
        _ => {}
    }
}

fn advance(w: &World, t: &Track, out: &mut Vec<Command>) {
    let elapsed = w.now() - t.start;
    if t.stage.invincible && elapsed >= t.value(IMMUNITY) {
        out.push(Command::Invincible(false));
    }
    // K193: tracking the title relative to the weapon rack gives the
    // same deceleration on X and Y. The slide ends before the last cel.
    let duration = t.value(SLIDE_MS);
    if duration > 0. {
        let u = (elapsed / duration).clamp(0., 1.);
        let distance = u * (2. - u);
        out.push(Command::Position([
            t.from.x + f64::from(t.from.dir) * t.value(DX) * distance,
            t.from.y + t.value(DY) * distance,
            t.pose.z,
        ]));
    }
}
