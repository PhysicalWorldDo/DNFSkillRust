//! Raging Dragon Slash uses independent dash and tornado clocks.
use super::*;

// These follow the caster but keep their own clocks during hit stops.
// Move1Back remains visible after recovery, including on the VP2 uppercut.
fn follow(name: &str) -> Effect {
    let mut fx = Effect::new(name);
    fx.follow = true;
    fx
}

pub(super) fn plan(w: &World, r: Request) -> Vec<Stage> {
    let last = r.variant == 2;
    let ready = Stage::new(if last { 49 } else { 48 })
        .manual_media()
        .enter(voice("SM_MENGRYONG_START"));
    let mut result = vec![ready, dash(w, r, last)];
    if !last {
        result.extend([Stage::new(49).manual_media(), dash(w, r, true)]);
    }
    result
}
fn dash(w: &World, r: Request, last: bool) -> Stage {
    let m = record(r.key);
    let speed = field(m, 2);
    let mut a = Stage::new(if last { 51 } else { 50 })
        .manual_media()
        .steer()
        .armor()
        .strike(Strike::new(if last { 45 } else { 44 }, if last { 2 } else { 1 }).pause(15.))
        .travel(Travel::Slide {
            speed,
            duration: -speed * 1000. / field(m, 3),
        })
        .enter(voice(if last {
            "SM_MENGRYONG_FIN"
        } else {
            "R_SM_MENGRYONG"
        }))
        .enter(follow("movespeedlinea_00").behind().at(0., 0., 30.))
        .enter(Effect::new("movespeedlineb_00").behind().at(0., 0., 30.))
        .enter(follow(if last {
            "move2front_05"
        } else {
            "move1front_05"
        }));
    let first = !last || r.variant == 2;
    if first {
        a = a.enter(follow("move1back_00").depth(-2));
    }
    a = a.enter(Effect::new("movedust_02").behind().rate(1.)).enter(
        Effect::new(if first { "slash1" } else { "slash2" })
            .attach()
            .depth(5),
    );
    if r.variant == 2 {
        a.guard = 0.9;
    } else {
        a.turn = last;
    }
    if learned(w, 239) > 0 {
        let chase = r.variant == 1;
        let mut tornado = Spawn::new(25534, "attack_sol")
            .path("tornadoloopfront_00")
            .life(if chase { 1500. } else { 500. })
            .delay(a.contact_interval)
            .scale(if chase { 1.7 } else { 1. })
            .frame_boxes()
            .on(When::Enter, Command::Defer)
            .on(
                When::Enter,
                Effect::new("tornadostart_00").depth(2).rate(1.).attach(),
            );
        tornado.stage.substep_while_idle = true;
        a = a.enter(voice("MENGRYONG_TORNADO")).enter(tornado);
    }
    a
}
pub(super) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    match (t.object, t.index, s) {
        (None, _, Signal::Button("A")) => out.push(Command::Local("dash", 1.)),
        (None, 1 | 3, Signal::Clock) => {
            // The deferred light-sword hit also stops the dash on its first update.
            if w.objects().iter().any(|o| {
                let blade = &o.track;
                blade.origin.cast == t.origin.cast
                    && blade.object == Some(20029)
                    && blade.elapsed == 0.
                    && blade.count > 0
            }) {
                out.push(Command::Pause(15.));
            }
        }
        (None, 1 | 3, Signal::Update) => {
            if w.objects().iter().any(|o| {
                o.track.origin.cast == t.origin.cast
                    && o.track.object == Some(25534)
                    && o.track.frame < 0
            }) {
                out.push(Command::Defer);
            }
        }
        (None, 1, Signal::Exit) if t.value("dash") == 0. && !w.held("A") => {
            out.push(Command::StopAfter)
        }
        (None, _, Signal::Contact(i))
            if t.variant() != 2 && w.actor().weapon == "light" && w.targets()[i].hp > 0 =>
        {
            if let Some(s) = t.strike() {
                out.push(
                    Spawn::new(20029, "")
                        .strike(Strike::new(&s.slot, &s.key).pause(0.))
                        .hide()
                        // 200 ms from contact. Spawn already waits one update.
                        .delay((200. - w.dt()).max(0.))
                        .life(60.)
                        .lock(i)
                        .into(),
                );
            }
        }
        (Some(25534), _, Signal::Enter) => {
            let mut back = Effect::new("tornadoloopback_00").behind().rate(1.).attach();
            back.hold_last = true;
            back.group = Some(t.origin.entity as u32);
            out.push(back.into());
            if t.variant() != 1 {
                return;
            }
            let target = w
                .targets()
                .iter()
                .enumerate()
                .filter(|(_, a)| a.hp > 0)
                .min_by(|(_, a), (_, b)| {
                    (a.pose.x - t.from.x)
                        .abs()
                        .total_cmp(&(b.pose.x - t.from.x).abs())
                });
            if let Some((i, _)) = target {
                out.push(Command::Local("chase", (i + 1) as f64));
            }
        }
        (Some(25534), _, Signal::Update) => {
            // Keep the local ANI clock looping independently of the object's life.
            let age = t.active_ms - w.dt();
            if t.stage.motion == "tornadoendfront_00" || age >= t.limit {
                out.push(Command::Position([t.previous.x, t.previous.y, t.from.z]));
                if t.stage.motion != "tornadoendfront_00" {
                    out.extend([
                        Command::Close,
                        Command::ClearLayers(Some(t.origin.entity as u32)),
                        Command::ObjectMotion("tornadoendfront_00".into(), 1.),
                        Effect::new("tornadoendback_00")
                            .behind()
                            .rate(1.)
                            .attach()
                            .into(),
                    ]);
                }
                return;
            }
            out.push(Command::LoopClip);
            let mut p = t.from;
            if let Some(target) = (t.value("chase") as usize)
                .checked_sub(1)
                .and_then(|i| w.targets().get(i))
                .filter(|a| a.hp > 0)
            {
                // VP1 starts homing after the opening frame. A bag 100 units
                // away was reached at 233–245 ms in both facing directions.
                let range = (age - t.frame_start(1)).max(0.) * 1.5;
                p.x += (target.pose.x - p.x).clamp(-range, range);
                p.y += (target.pose.y - p.y).clamp(-range, range);
            } else {
                // After the 100 ms stationary phase the twister accelerates
                // over 400 ms, reaching 488–496 units at the last moving tick.
                let ms = (age - 100.).max(0.);
                p.x += (ms * ms / 320.).trunc() * p.dir as f64;
            }
            out.push(Command::Position([p.x, p.y, p.z]));
            // Each target gets one collision, then a repeat on the following
            // update and further direct hits roughly every 32 ms.
            let count = if t.variant() == 1 { 11 } else { 4 };
            for (&i, &first) in &t.first_contact {
                let n = t.contacts(i);
                if n < count && t.active_ms - first >= w.dt() + 32. * (n - 1) as f64 {
                    out.push(Command::Rehit(i));
                }
            }
        }
        _ => {}
    }
}
