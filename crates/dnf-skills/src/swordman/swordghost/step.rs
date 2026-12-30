//! Ghost Step records contacts during traversal. A linked sword is paid
//! separately and only replaces the dash if that payment succeeds.
use super::*;
use crate::common::group::multi;
fn scale(w: &World) -> f64 {
    if learned(w, 300) > 0 {
        1. + field(record(w.selection().key.profession().skill(300)), 2) / 1000.
    } else {
        1.
    }
}
pub(super) fn plan(w: &World, r: Request) -> Vec<Stage> {
    let m = record(r.key);
    let distance = field(m, 0);
    let mut h = Strike::new(129, "").pause(0.);
    h.scale = scale(w);
    vec![
        Stage::new(229).ms(field(m, 5)).named("鬼步架势"),
        Stage::new(230)
            .invincible()
            .strike(h)
            .frame(
                0,
                Effect::new("spiritmovedashsmoke_00")
                    .at(0., 1., 0.)
                    .rate(1.),
            )
            .frame(
                1,
                Effect::new("spiritmovefinisheffect_00")
                    .at(distance, 1., 0.)
                    .rate(1.),
            )
            .frame(
                1,
                Effect::new("spiritmovedasheffect_00")
                    .at(distance, 1., 0.)
                    .rate(1.),
            )
            .frame(
                1,
                Effect::new("spiritmovefinishsmoke_00")
                    .at(distance, 1., 0.)
                    .rate(1.)
                    .scale(scale(w)),
            ),
    ]
}
pub(super) fn input(w: &World, key: &str) -> Option<InputAction> {
    let r = w.selection();
    if key == "jump" {
        return Some(InputAction::Cancel);
    }
    let mut chain = None;
    let req = if key == "linked" && r.key.id == 283 {
        linked(w, 288, None)?
    } else if key == "A" && r.key.id == 452 {
        let (next, index) = crate::chain::next(w)?;
        chain = Some(index);
        next
    } else if key == "A" {
        r
    } else {
        return None;
    };
    let v = req.variant;
    let (motion, slot, after) = match req.key.id {
        5 => (231, 130, 232),
        282 if learned(w, 304) > 0 => (226, 145, 227),
        282 => (231, 148, 232),
        288 => (213, 131, 214),
        292 => (228, 146, 245),
        293 if v == 1 => (397, 211, 396),
        295 => (217, 118, 218),
        302 if v == 1 => (407, 166, 406),
        302 => (261, 166, 262),
        337 => (285, 188, 286),
        _ => return Some(InputAction::Refuse("stance")),
    };
    let skip = v == 2 && matches!(req.key.id, 292 | 295);
    let mut h = Strike::new(slot, "").pause(0.);
    h.sound = Some(String::new());
    h.scale = scale(w);
    if skip {
        h.depth_scale =
            (field(record(req.key), if req.key.id == 292 { 12 } else { 11 }) + 20.) / 100.;
    }
    let dash = Stage::new(motion)
        .invincible()
        .strike(h)
        .enter(Command::Local("sword", req.key.id as f64))
        .enter(Command::Local("variant", v as f64))
        .enter(Effect::new(after.to_string()));
    let mut ops = vec![Command::Branch(Box::new(dash))];
    if skip {
        ops.push(Command::Cooldown(283, 0.));
    }
    if let Some(i) = chain {
        ops.extend([
            Command::Set("chainIndex", i as f64),
            Command::Set("chainLast", w.now()),
        ]);
    }
    Some(InputAction::Apply(vec![Command::Parallel(req, ops)]))
}
fn relay(i: usize, r: Request, key: &str) -> Spawn {
    Spawn::new(30582, key)
        .source(r)
        .strike(Strike::new(-1, key).pause(0.))
        .life(65.)
        .lock(i)
        .hide()
}
fn release(w: &World, t: &Track, i: usize, out: &mut Vec<Command>) {
    if w.targets()[i].hp <= 0 {
        return;
    }
    let id = t.value("sword") as u32;
    let Some(sword) = linked(w, id, Some(t.value("variant") as u32)) else {
        return;
    };
    let mut group = |r: Request, key: &str, delay: f64| {
        let (n, ms) = multi(w, r, key);
        for j in 0..n {
            out.push(relay(i, r, key).delay(delay + j as f64 * ms).into());
        }
        delay + n as f64 * ms
    };
    group(t.request(), "attack", 0.);
    let mut delay = 0.;
    if id == 337 {
        delay = group(sword, "bsattack_sm", delay);
        group(sword, "bsfinish_sm", delay);
    } else if let Some(keys) = record(sword.key).manifest["damageKeys"].as_array() {
        for key in keys.iter().filter_map(|k| k["name"].as_str()) {
            delay = group(sword, key, delay);
        }
        if id == 282 && learned(w, 304) > 0 {
            group(linked(w, 304, None).unwrap(), "attack", delay);
        }
    }
}
pub(super) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    if t.origin.entity != 0 {
        return;
    }
    let r = t.request();
    let m = record(r.key);
    match (t.index, s) {
        (0, Signal::Button("X")) => out.push(Command::Next),
        (0, Signal::Button("A")) if w.selection().key.id == 283 => out.push(Command::Next),
        (1, Signal::Frame(f))
            if t.value("sword") == 0. && marker(t, f, "start attack").is_some() =>
        {
            let interval = field(m, 3);
            let n = multi(w, r, "attack").0;
            let mut timer = Stage::timer("stepSlash", interval * n as f64);
            // The dash ends before any of its three one-shot hits land.
            timer.substep_while_idle = true;
            for &i in &t.targets {
                let mut hit = relay(i, r, "attack").life(1.);
                hit.stage.substep_while_idle = true;
                for k in 1..n {
                    timer = timer.at(k as f64 * interval, hit.clone());
                }
                timer = timer.exit(hit);
            }
            out.push(timer.timeline());
        }
        (1, Signal::Update) => {
            let at = anchor(t, "start move").unwrap_or(0.);
            let u = ((t.elapsed - at) / field(m, 1)).clamp(0., 1.);
            let x = t.from.x + t.pose.dir as f64 * (field(m, 0) * (1. - (1. - u).powi(2))).round();
            out.push(Command::Position([x, t.pose.y, t.pose.z]));
            if t.value("sword") == 288. {
                for &i in &t.targets {
                    let target = &w.targets()[i];
                    if target.statuses.contains_key("overpower") && !target.fixed {
                        out.push(Command::MoveTarget(
                            i,
                            [target.pose.x + x - t.pose.x, target.pose.y, 0.],
                        ));
                    }
                }
            }
            if t.value("sword") > 0.
                && t.value("released") == 0.
                && t.elapsed >= anchor(t, "start attack").unwrap_or(0.)
            {
                out.push(Command::Local("released", 1.));
                for &i in &t.targets {
                    release(w, t, i, out);
                }
            }
        }
        (1, Signal::Contact(i)) if t.value("released") > 0. => release(w, t, i, out),
        (1, Signal::Contact(i)) if t.value("sword") == 288. && !w.targets()[i].fixed => {
            out.push(Command::Status(
                i,
                "overpower",
                anchor(t, "start attack").unwrap_or(t.limit) - t.elapsed,
            ));
        }
        _ => {}
    }
}
