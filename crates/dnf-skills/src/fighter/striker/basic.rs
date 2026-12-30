//! Normal, dash and air attacks are free actions. Each successful
//! pursuit step has a distinct payment and a frame-defined cancel window.
use super::*;
use crate::common::cost::cost;

const JUMP: &str = "character/fighter/animation/jump.ani";
fn free(w: &World, id: u32, name: &str, seq: Vec<Stage>) -> Plan {
    let mut r = w.selection();
    r.key.id = id;
    r.level = learned(w, id);
    let mut plan = Plan::new(r, name, w.actor().speed / 100., seq);
    plan.free = true;
    plan.weapon_pause = weapon_pause("glove");
    plan
}
fn basic(w: &World) -> Plan {
    let index = w.combo() % 4;
    let a = Stage::new(format!("attack{}", index + 1))
        .whole()
        .hit(format!("attackInfo{}", index + 1), "attack");
    let mut p = free(w, 174, "basic", vec![a]);
    if w.has("powerFist") {
        p.rate = (w.actor().speed - w.var("fistSlow")).max(25.) / 100.;
    }
    p.basic = true;
    p
}
fn slide(w: &World, col: usize) -> Travel {
    let m = record(w.selection().key.profession().skill(84));
    let v = field(m, col);
    Travel::Slide {
        speed: v,
        duration: -1000. * v / field(m, col + 1),
    }
}
fn dash(w: &World, queue: bool) -> Plan {
    let running = w.selection().key.id == 84 && w.actor().gait == dnf_sim::world::Gait::Run;
    // The running shoulder uses the movement channel, before the skill's
    // first 1200-unit slide. The dash can cross the stationary bag.
    let travel = if running {
        Travel::Slide {
            speed: 485. * 1.699 / speed(w, 0.).max(0.01),
            duration: 485000. / 2724.,
        }
    } else {
        slide(w, 4)
    };
    let dash = Stage::new("dashAttack")
        .follow_shortcut(84)
        .hit("dashInfo", "attack")
        .travel(travel)
        .enter(Command::Local("running", if running { 1. } else { 0. }))
        .enter(voice("R_FT_PAM_BREAST"))
        .enter(Command::Local("queue", if queue { 1. } else { 0. }));
    free(
        w,
        174,
        "dashAttack",
        vec![if running { dash } else { dash.whole() }],
    )
}

pub(super) fn jump(w: &World, demo: bool) -> Plan {
    let mut a = Stage::new(JUMP).whole().rate(1.).enter(voice("FT_JUMP"));
    if demo {
        a = a.enter(Command::Local("demo", 1.));
    }
    free(w, 0, "jump", vec![a])
}
fn air_attack(w: &World, elapsed: f64) -> Plan {
    let a = Stage::new("airAttack")
        .whole()
        .hit("airInfo", "attack")
        .enter(voice("R_FT_KICK_JUMP"))
        .enter(Command::Local("launch", elapsed));
    let mut land = Stage::new(JUMP).whole().rate(1.).named("touchdown");
    land.start_frame = 1;
    land.air_state = true;
    let mut p = free(w, 174, "airBasic", vec![a, land]);
    p.interrupt = true;
    p.cancel_reason = "airCancel";
    p.air = true;
    p
}

pub(super) fn input(w: &World, key: &str) -> Option<InputAction> {
    let r = w.selection();
    let id = r.key.id;
    let pursuit = matches!(id, 84 | 85);
    match key {
        "linked" if id == 174 => linked(w, 5, Some(0)).map(InputAction::Cast),
        "linked" if id == 511 => Some(if w.active().is_some() {
            InputAction::Refuse("busy")
        } else {
            InputAction::Apply(vec![Command::Set("pieces", (w.var("pieces") + 1.) % 6.)])
        }),
        "jump" => Some(InputAction::Play(jump(w, false))),
        "linked" | "A" if pursuit && (key == "linked" || id == 85) && w.active().is_none() => {
            Some(if learned(w, 84) == 0 {
                InputAction::Refuse("level")
            } else {
                InputAction::Play(dash(w, key == "A"))
            })
        }
        "A" if id == 174 && r.variant == 1 => Some(InputAction::Play(dash(w, false))),
        "A" if id == 174 && r.variant == 2 => Some(InputAction::Play(jump(w, true))),
        "X" if w.actor().pose.z > 0. && (id == 174 || w.active()?.skill() == 0) => Some(
            InputAction::Play(air_attack(w, w.now() - w.active()?.start)),
        ),
        "X" if w.active().is_none()
            && w.x_axis() != 0
            && (id == 174 || pursuit || w.actor().gait == dnf_sim::world::Gait::Run) =>
        {
            Some(InputAction::Play(dash(w, false)))
        }
        "X" => Some(InputAction::Play(basic(w))),
        "A" if matches!(id, 174 | 186 | 501 | 511) => Some(InputAction::Play(basic(w))),
        _ => None,
    }
}

fn pursuit(w: &World) -> Plan {
    let r = linked(w, 84, Some(0)).unwrap();
    let count = if learned(w, 85) > 0 { 4 } else { 2 };
    let stages = (0..count)
        .map(|i| {
            let mut a = Stage::new(68 + i).hit(30 + i, i + 1);
            if w.selection().key.id != 84 {
                a = a.whole();
            }
            if i < 3 {
                a = a.travel(slide(w, i * 2));
            }
            a
        })
        .collect();
    let mut p = Plan::new(r, "pursuit", speed(w, 0.), stages);
    p.cost = cost(w, r);
    p.weapon_pause = 80.;
    p
}

fn follow(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    let first = t.skill() == 174;
    let can_extend = first || t.index + 1 < if learned(w, 85) > 0 { 4 } else { 2 };
    match s {
        Signal::Enter if !first => {
            out.extend([Command::Local("queue", 0.), Command::Local("chain", 0.)])
        }
        Signal::Button(key @ ("A" | "X")) => out.push(if can_extend {
            Command::Local("queue", if key == "A" { 2. } else { 1. })
        } else {
            Command::Refuse("window")
        }),
        Signal::Frame(f)
            if t.motion
                .markers
                .iter()
                .any(|m| m.frame == f && m.tag.ends_with("cancle")) =>
        {
            out.push(Command::Local("chain", 1.))
        }
        Signal::Travel if t.value("running") == 0. => {
            let p = t.previous;
            let dir = p.dir as f64;
            let distance = w
                .targets()
                .iter()
                .filter(|a| a.hp > 0 && a.mode != "immune" && (a.pose.y - p.y).abs() <= 30.)
                .map(|a| (a.pose.x - p.x) * dir)
                .filter(|x| *x >= 0.)
                .fold(f64::INFINITY, f64::min);
            if (t.pose.x - p.x) * dir > distance - 36. {
                out.push(Command::Position([
                    p.x + dir * (distance - 36.).max(0.),
                    p.y,
                    p.z,
                ]));
            }
        }
        Signal::Update
            if t.value("chain") > 0.
                && can_extend
                && t.value("failed") == 0.
                && t.elapsed < t.limit
                && (t.value("queue") > 0. || w.held("A") || w.held("X")) =>
        {
            // Holding X through a missed pursuit does not start a second swing.
            if !first
                && w.selection().key.id == 84
                && t.count == 0
                && !w.held("A")
                && t.value("queue") != 2.
            {
                return;
            }
            let plan = pursuit(w);
            if !w.has_mp(plan.cost.mp) {
                out.extend([Command::Refuse("mp"), Command::Local("failed", 1.)]);
            } else if first {
                out.extend([
                    Command::FollowUp(Box::new(plan)),
                    Command::Conclude("dashCancel"),
                    Command::Finish,
                ]);
            } else {
                out.extend([Command::StageCost(plan.cost.mp), Command::Next]);
            }
        }
        Signal::Exit if !first && t.elapsed >= t.limit => out.push(Command::StopAfter),
        Signal::Contact(i) if !first && t.index > 0 => {
            let mut e = Effect::new(format!(
                "character/fighter/effect/animation/dashafterdash/dashafterdash{}ls.ani",
                t.index + 1
            ))
            .rate(1.);
            e.target = Some(i);
            out.push(e.into());
        }
        _ => {}
    }
}

pub(super) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    if t.object.is_some() {
        return;
    }
    match t.stage.name.as_str() {
        "basic" => {
            if let Signal::Frame(f) = s
                && t.value("swung") == 0.
                && !t.motion.clock.frames[f as usize].attack_boxes.is_empty()
            {
                out.push(Command::Local("swung", 1.));
                if let Some(key) = w.weapon_cue(t.request().key, w.combo() % 2) {
                    out.push(voice(key));
                }
            }
        }
        // A player may choose pursuit after crossing the cancel marker.
        "dashAttack" | "pursuit"
            if matches!(w.selection().key.id, 84 | 85) || matches!(s, Signal::Frame(_)) =>
        {
            follow(w, t, s, out)
        }
        "touchdown" if s == Signal::Update && t.frame < 13 => out.push(Command::Seek(13)),
        "jump" | "airBasic" if s == Signal::Update => {
            let jump = t.skill() == 0;
            use crate::fighter::jump::{GRAVITY, LIFT, height};
            let ms = if jump {
                w.now() - t.start
            } else {
                t.elapsed + t.value("launch")
            };
            // Free practice allows choosing an air shortcut after takeoff.
            // Its height cannot depend on which entry was selected on the ground.
            let (sec, velocity, gravity, z) = if w.has("leap") {
                let sec = ms / 1000.;
                let v = 710. * w.var("leapHeight").sqrt();
                (sec, v, 1700., ((v - 850. * sec) * sec).round().max(0.))
            } else {
                let sec = (ms - 100.).max(0.) / 1000.;
                (sec, LIFT, GRAVITY, height(0., LIFT, sec))
            };
            out.push(Command::Position([t.pose.x, t.pose.y, z]));
            if !jump {
                if z == 0. {
                    out.push(Command::Next);
                }
                return;
            }
            if t.frame < 7 && sec * gravity >= velocity {
                if t.value("demo") > 0. {
                    out.extend([
                        Command::FollowUp(Box::new(air_attack(w, ms))),
                        Command::Conclude("airCancel"),
                        Command::Finish,
                    ]);
                } else {
                    out.push(Command::Seek(7));
                }
            }
            if z == 0. && sec * gravity >= velocity && t.frame < 13 {
                out.push(Command::Seek(13));
            }
        }
        _ => {}
    }
}
