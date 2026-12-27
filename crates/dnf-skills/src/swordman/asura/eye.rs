use super::*;
use crate::common::group::multi;

pub(crate) fn weapon(w: &World, key: u32) -> Spawn {
    let thunder = learned(w, 230) > 0;
    let r = linked(w, 88, None).unwrap();
    if key == 5 {
        return Spawn::new(if thunder { 109037712 } else { 109037711 }, 5).source(r);
    }
    let id = match (thunder, key) {
        (true, 6) => 38012,
        (false, 6) => 20055,
        (true, _) => 38014,
        _ => 20057,
    };
    Spawn::new(id, "")
        .source(r)
        .x(if key == 4 { 50. } else { 100. })
        .on(When::Enter, Command::Local("eyeKey", key as f64))
}
pub(super) fn next(w: &World) -> InputAction {
    let i = w.var("eyeCycle") as u32;
    InputAction::Apply(vec![
        weapon(w, i % 3 + 5).into(),
        Command::Add("eyeCycle", 1.),
    ])
}
pub(super) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    if t.stage.name == "waveEye" {
        if matches!(s, Signal::Exit) && w.actor().hp > 0 {
            out.push(
                Spawn::new(if learned(w, 230) > 0 { 38015 } else { 20058 }, "finish")
                    .x(110.)
                    .into(),
            );
        }
        return;
    }
    if !matches!(s, Signal::Update) || t.value("eyeKey") == 0. || t.value("done") > 0. {
        return;
    }
    let key = format!("attack{}", t.value("eyeKey") as u32);
    let (count, interval) = multi(w, t.request(), &key);
    if t.value("tail") == 0. {
        if t.elapsed < t.limit {
            return;
        }
        tail(w, t, 1, out);
        let path = w
            .library()
            .object_attack(t.object.unwrap(), 0)
            .unwrap_or_default();
        out.extend([
            Command::Local("appeared", w.now()),
            Command::ClockAt(t.elapsed - t.limit),
            Command::Install(Strike::new(path, key).pause(0.)),
        ]);
    } else {
        let age = w.now() - t.value("appeared");
        if age >= count as f64 * interval {
            out.extend([Command::Local("done", 1.), Command::Close]);
            tail(w, t, 2, out);
        } else {
            if t.elapsed >= t.limit {
                out.extend([Command::Seek(0), Command::ClockAt(t.elapsed - t.limit)]);
            }
            let n = (age / interval).floor();
            if n > t.value("hits") {
                out.extend([Command::Clear, Command::Local("hits", n)]);
            }
        }
    }
}
