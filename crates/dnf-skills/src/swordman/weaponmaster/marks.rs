//! The sensing strike pays for a mark. Only a target actually struck
//! by that cast can receive the delayed cuts.
use super::*;
use crate::common::group::multi;
use dnf_sim::control::{VolumeOrigin, bounds, overlaps, scale_box};
use dnf_sim::world::edge;

const SPIN: u32 = 3;
const MIRAGES: u32 = 139;

fn spin(variant: u32) -> Effect {
    let mut layer = Effect::new("charge_spin_eff")
        .depth(3)
        .scale(if variant == 1 { 1.5 } else { 1. });
    layer.group = Some(SPIN);
    layer.follow = true;
    layer
}

pub(super) fn mind(w: &World, r: Request) -> Vec<Stage> {
    let mut charging = Effect::new("charging").depth(2).attach();
    charging.hold_last = true;
    let mut charge = Stage::new(if w.actor().weapon == "short" {
        136
    } else {
        135
    })
    .manual_media()
    .hit(87, "")
    .ms(if r.variant == 2 { 90. } else { 150. })
    .enter(charging)
    .enter(spin(r.variant));
    charge.invincible = r.variant == 1;
    let mut hit = Strike::new(87, "");
    hit.scale = if r.variant == 1 { 1.5 } else { 1. };
    hit.sound = w.weapon_cue(r.key, 2).map(str::to_string);
    vec![
        charge,
        Stage::new(137)
            .manual_media()
            .invincible()
            .strike(hit)
            .at(8., Command::Trigger("sense"))
            .enter(voice("SM_GUE_FLEETNESS")),
    ]
}

pub(super) fn flash(w: &World, r: Request) -> Result<Vec<Stage>, &'static str> {
    let air = w.actor().pose.z > 0.;
    if air && (r.variant != 2 || w.actor().pose.z > 175.) {
        return Err("airborne");
    }
    let speed = rate(w, r.key);
    // The VP1 ready motion reports 407.2% for a 162.9% blade.
    let ready = if r.variant == 1 {
        (speed * 2500.).trunc() / 1000.
    } else {
        speed
    };
    let mut start = Stage::new(if air { 421 } else { 161 })
        .manual_media()
        .rate(ready);
    if air {
        start = start.enter(Effect::new("flashcutvp2airreadyeffect_00").attach());
    }
    let mut cut = Spawn::new(26051, 1)
        .path(if air {
            "flashcutjumpcut"
        } else {
            "flashcutcut"
        })
        .map_hit(|s| s.window(0., 300.))
        .life(f64::INFINITY);
    // The hitbox closes well before delayAttack. The same 26051 owns
    // the delayed cuts even after the caster has returned to idle.
    cut.stage.substep_while_idle = true;
    if r.variant == 2 {
        cut = cut.scale(1.59).map_hit(|mut a| {
            a.key.clear();
            a.sound = Some(String::new());
            a
        });
    }
    Ok(vec![
        start,
        Stage::new(162).manual_media().enter(cut),
        Stage::new(if air { 422 } else { 163 }).manual_media(),
    ])
}

pub(super) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    if t.skill() == 258 {
        return flash_event(w, t, s, out);
    }
    if let Some(object) = t.object {
        match (object, s) {
            (25531 | 109128379, Signal::Update) => mark(w, t, out),
            (25531, Signal::Contact(i)) if t.strike().is_some_and(|s| s.key == "attack1") => {
                shock(w, t, i, out);
            }
            (30582, Signal::Contact(i)) => shock(w, t, i, out),
            _ => {}
        }
        return;
    }
    let r = t.request();
    let m = record(r.key);
    // Layer 3 wraps its four frames through the stance change. Its ANI
    // contains no loop flag, so renew the draw until the caster exits.
    if s == Signal::Update
        && !w.effects().iter().any(|fx| {
            fx.track.origin.cast == t.origin.cast && fx.track.value("group") == SPIN as f64
        })
    {
        out.push(spin(r.variant).into());
    }
    match (t.index, s) {
        (0, Signal::Update) if t.elapsed >= 68. && t.value("release") == 0. => {
            let max = field(m, 3) + if r.variant == 1 { 1500. } else { 0. };
            if w.held("A") && t.value("held") < max {
                out.extend([
                    Command::Local("held", t.value("held") + w.dt()),
                    Command::Extend(w.dt()),
                    Command::RepeatMotion,
                ]);
                if w.actor().weapon == "short" {
                    for (i, target) in w.targets().iter().enumerate() {
                        let p = target.pose;
                        if (p.x - t.pose.x).abs() < 520. {
                            out.push(Command::PullTarget(
                                i,
                                [
                                    p.x + (t.pose.x + t.pose.dir as f64 * 98. - p.x) * 0.2,
                                    p.y,
                                    p.z,
                                ],
                            ));
                        }
                    }
                }
            } else if t.value("held") > 0. {
                out.push(Command::Local("release", 1.));
            }
        }
        (1, Signal::Enter) if r.variant == 1 => {
            for col in [16, 18] {
                let (x, y) = (field(m, col), field(m, col + 1));
                let mut body = Effect::new("swordofmindmiragebody")
                    .at(x, y, 0.)
                    .behind()
                    .rate(1.)
                    .attach();
                body.group = Some(MIRAGES);
                out.push(body.into());
                // The two arcs are visible even on a miss. Each follows its
                // mirage's 70 ms lead-in and uses its own ANI alpha.
                out.push(
                    Effect::new("slashfront_00")
                        .at(x, y, 0.)
                        .behind()
                        .rate(1.)
                        .attach()
                        .into(),
                );
            }
            out.push(Command::LayerAlpha(MIRAGES, 100));
        }
        (1, Signal::Trigger("sense")) => sense(w, t, out),
        (1, Signal::Contact(i)) => {
            if t.count == 1 {
                out.push(Command::Shake {
                    power: 1.,
                    duration: 100.,
                });
            }
            if t.count == 1 && r.variant != 2 {
                out.extend([
                    voice("SWORD_OF_MIND_SPOT"),
                    Command::Schedule(w.now() + 210., vec![voice("SWORD_OF_MIND_SLASH")]),
                ]);
            }
            let arm = Command::Local("armed", 1.);
            if let Some(o) = w
                .objects()
                .iter()
                .find(|o| o.track.origin.cast == t.origin.cast && o.anchor == Some(i))
            {
                out.push(Command::Object(o.track.origin.entity, vec![arm]));
            } else {
                // A moving target can enter the slash after detection.
                out.push(scar(w, t, i).on(When::Enter, arm).into());
            }
            if w.actor().weapon == "blunt" {
                out.push(Command::Status(i, "stun", 1800.));
            }
        }
        (_, Signal::Interrupt) => out.push(Command::ClearLayers(Some(SPIN))),
        (1, Signal::Exit) => {
            out.push(Command::ClearLayers(Some(SPIN)));
            if r.variant == 1 {
                for col in [16, 18] {
                    out.push(
                        Effect::new("smokefront_00")
                            .at(field(m, col), field(m, col + 1), 0.)
                            .behind()
                            .rate(1.)
                            .into(),
                    );
                }
            }
            let top = t
                .targets
                .iter()
                .copied()
                .min_by_key(|i| -w.targets()[*i].hp);
            if top.is_none() && r.variant == 2 {
                out.push(Command::Cooldown(235, 4000.));
            }
            if learned(w, 239) > 0
                && let Some(i) = top
                && let Some(o) = w
                    .objects()
                    .iter()
                    .find(|o| o.anchor == Some(i) && o.track.origin.cast == t.origin.cast)
            {
                out.push(Command::Object(
                    o.track.origin.entity,
                    vec![Command::Local("top", 1.)],
                ));
            }
        }
        _ => {}
    }
}

// The object registers during the wind-up of 137, before the sensing
// contact. Preview its first attack volume, but leave the object unarmed
// until the normal contact path confirms this cast and target.
fn sense(w: &World, t: &Track, out: &mut Vec<Command>) {
    let Some(frame) = t
        .motion
        .clock
        .frames
        .iter()
        .find(|f| !f.attack_boxes.is_empty())
    else {
        return;
    };
    let Some(hit) = t.strike() else { return };
    let p = t.pose;
    let origin = VolumeOrigin::new(p.x, p.y, p.z, p.dir);
    for (i, target) in w.targets().iter().enumerate() {
        if target.hp <= 0 || target.mode == "immune" || t.targets.contains(&i) {
            continue;
        }
        let q = target.pose;
        let hurt = bounds(target.hurt(), VolumeOrigin::new(q.x, q.y, q.z, 1));
        if frame.attack_boxes.iter().any(|b| {
            let local = scale_box(b.map(f64::from), hit.scale * t.scale);
            overlaps(bounds(local, origin), hurt)
        }) {
            out.push(scar(w, t, i).into());
        }
    }
}

fn scar(w: &World, t: &Track, i: usize) -> Spawn {
    let (id, path) = if t.variant() == 2 {
        (109128379, "swordofmindcploop_00")
    } else {
        (25531, "newhit")
    };
    let mut o = Spawn::new(id, "")
        .path(path)
        .target(i)
        .at(0., 0., (w.targets()[i].hurt()[5] * 0.7).round())
        .on(When::Enter, Command::Local("victim", i as f64))
        .on(When::Enter, Command::Local("held", t.value("held")))
        .on(
            When::Enter,
            Command::Local("cuts", multi(w, t.request(), "attack1").0 as f64),
        );
    // The mark keeps ticking between the caster's recovery and the finisher.
    o.stage.substep_while_idle = true;
    o
}

fn shock(w: &World, t: &Track, i: usize, out: &mut Vec<Command>) {
    let target = &w.targets()[i];
    if w.actor().weapon != "light" || target.control_immune || target.hp <= 0 {
        return;
    }
    let r = t.request();
    let m = record(r.key);
    let life = row(m, r.level, 16);
    // First receiver write is on the next update. Later cuts refresh the
    // same cast/target window without restarting its half-second clock.
    let interval = 500.;
    out.push(Command::Chance(
        row(m, r.level, 13) / 1000.,
        vec![
            Command::Status(i, "shock", life),
            Command::Periodic {
                target: i,
                key: "attack4",
                interval,
                delay: Some(w.dt()),
                duration: (life / interval).floor() * interval,
            },
        ],
    ));
}

fn delayed_cut(w: &World, t: &Track, victim: usize, out: &mut Vec<Command>) {
    if t.stage.motion == "swordofmindcpfinish_00" {
        return;
    }
    // The 720 ms end layer overlaps the original loop. Only the transition
    // to finish submits the two independent hit objects in the same update.
    if t.elapsed < 750. {
        return;
    }
    if t.value("closing") == 0. {
        out.push(
            Effect::new("swordofmindcploopend_00")
                .rate(1.)
                .attach()
                .into(),
        );
        out.push(Command::Local("closing", t.elapsed));
        return;
    }
    if t.elapsed - t.value("closing") < 720. {
        return;
    }
    out.push(Command::ObjectMotion("swordofmindcpfinish_00".into(), 1.));
    let slot = w.library().object_attack(109128379, 0).unwrap_or("");
    out.push(
        Spawn::new(30582, "")
            .from(t.pose)
            .strike(Strike::new(slot, "attack2").pause(100.))
            .lock(victim)
            .life(100.)
            .hide()
            .into(),
    );
    if t.value("top") > 0. {
        let slot = w.library().object_attack(109128388, 0).unwrap_or("");
        out.push(
            Spawn::new(109128388, "")
                .from(t.pose)
                .target(victim)
                .at(0., 0., t.pose.z - w.targets()[victim].pose.z)
                .path("cross_eff")
                .strike(Strike::new(slot, "attack_sol").pause(260.))
                .into(),
        );
    }
}

fn mark(w: &World, t: &Track, out: &mut Vec<Command>) {
    let victim = t.value("victim") as usize;
    if t.value("armed") == 0. {
        if t.elapsed >= 240. {
            out.push(Command::Finish);
        }
        return;
    }
    if w.targets()[victim].hp <= 0 {
        out.push(Command::Finish);
        return;
    }
    if t.variant() == 2 {
        return delayed_cut(w, t, victim, out);
    }
    let blunt = w.actor().weapon == "blunt";
    let change = |p: &str| Command::ObjectMotion(p.into(), 1.);
    let attack = |n: usize, k: &str, ms| {
        Strike::new(w.library().object_attack(25531, n).unwrap_or(""), k).pause(ms)
    };
    if t.value("ending") > 0. {
        if t.value("top") > 0. && w.now() - t.value("ending") >= 225. {
            out.extend([
                Command::Local("top", 0.),
                change("cross_eff"),
                Command::Install(attack(2, "attack_sol", 260.)),
            ]);
        }
        return;
    }
    if t.stage.motion == "newhit" {
        if t.elapsed < t.limit {
            return;
        }
        out.push(change(if blunt {
            "dunhit1_hit_smoke"
        } else {
            "hit1_smoke"
        }));
    } else if t.elapsed >= t.limit {
        out.push(Command::Seek(0));
    }
    let left = t.value("cuts");
    if left > 0. {
        let due = t.value("next");
        if w.now() >= due {
            // The sixth cut clears hit stop before the very next update.
            let pause = if left == 1. { 0. } else { 20. };
            let at = if due == 0. { w.now() } else { due };
            out.extend([
                Command::Targeted(victim, attack(0, "attack1", pause)),
                Command::Local("cuts", left - 1.),
                Command::Local("next", at + field(record(t.request().key), 2)),
            ]);
        }
        return;
    }
    out.extend([
        change(if blunt {
            "dunhit_finish_last_hit"
        } else {
            "last_hit"
        }),
        Command::Targeted(victim, attack(1, "attack2", 100.)),
        Command::Local("ending", w.now()),
    ]);
}

fn flash_event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    let r = t.request();
    if let Some(id) = t.object {
        if id != 26051 || s != Signal::Update || t.value("release") == 0. {
            return;
        }
        let index = t.value("cut") as u32;
        let count = t.value("cuts") as u32;
        if index >= count {
            out.push(Command::Finish);
            return;
        }
        if w.now() < t.value("release") + index as f64 * t.value("interval") {
            return;
        }
        // The last of the six submissions is the finisher. Group 2
        // has no repeated attack, so its only submission is attack3.
        let (slot, key) = if index + 1 == count {
            (102, 3)
        } else {
            (101, 2)
        };
        for &i in t.first_contact.keys() {
            if w.targets()[i].hp > 0 {
                let mut hit = Strike::new(slot, key).pause(0.);
                hit.direct = Some(i);
                let mut receiver = Spawn::new(30582, "").strike(hit).life(1.).hide();
                receiver.stage.substep_while_idle = true;
                // The last grounded receiver settles in the same update
                // as 26051's destruction, just before the destructor runs.
                if key == 3 && t.stage.motion == "flashcutcut" {
                    receiver.stage.order = -1;
                }
                out.push(receiver.into());
            }
        }
        out.push(Command::Local("cut", (index + 1) as f64));
        return;
    }
    if matches!(s, Signal::Frame(f) if t.marker(f, "createBackground").is_some()) {
        // The ground marker precedes this update's axis step. Both layers
        // stay at the camera center, 50 units behind and clipped to the map.
        let mut at = t.pose;
        let offset = at.dir as f64 * 50.;
        at.x = if t.from.z > 0. {
            at.x + offset
        } else {
            (t.previous.x - offset).clamp(533., 1034.)
        };
        at.y -= 70.;
        at.z = 0.;
        // Ground draws are BG_02, body, BG_01 even without a target.
        let beam_depth = if t.from.z > 0. { -2 } else { 1 };
        for (i, depth) in [(1, beam_depth), (2, -3)] {
            let fx = Effect::new(format!("flashcutbg_0{i}"))
                .depth(depth)
                .rate(1.);
            out.push(Command::EffectAt(at, fx));
        }
        return;
    }
    if t.index == 1 && s == Signal::Travel {
        let stop = t
            .motion
            .markers
            .iter()
            .find(|m| m.tag == "movestop")
            .map_or(t.limit, |m| t.frame_start(m.frame as usize));
        let air = t.from.z > 0.;
        let start = if air { t.frame_start(1) } else { 0. };
        let u = ((t.elapsed - start) / (stop - start).max(1.)).clamp(0., 1.);
        let base = field(record(r.key), 0);
        let dist = if r.variant == 2 {
            (base * 1.6).trunc() - 1.
        } else {
            base
        };
        let dir = t.pose.dir as f64;
        let end = edge(t.from.x + dir * (dist + 6.)) - dir * 6.;
        let x = t.from.x + (end - t.from.x) * u * (2. - u);
        out.push(Command::Position([
            if air { x.round() } else { x.trunc() },
            t.pose.y,
            (t.from.z * (1. - u)).round(),
        ]));
        return;
    }
    let release = matches!(s, Signal::Frame(f) if t.marker(f, "delayAttack").is_some());
    if !(release || s == Signal::Interrupt || (t.index == 2 && s == Signal::Exit)) {
        return;
    }
    let Some(cut) = w
        .objects()
        .iter()
        .map(|o| &o.track)
        .find(|o| o.origin.cast == t.origin.cast && o.object == Some(26051))
    else {
        return;
    };
    if release && !cut.first_contact.is_empty() {
        let (count, interval) = multi(w, r, "attack2");
        out.push(Command::Object(
            cut.origin.entity,
            vec![
                Command::Close,
                Command::Local("release", w.now()),
                Command::Local("cuts", count as f64),
                Command::Local("interval", interval),
            ],
        ));
    } else if cut.value("release") == 0. && (!release || r.variant == 2) {
        // On a miss the regular versions keep the sensor until recovery.
        out.push(Command::Object(cut.origin.entity, vec![Command::Finish]));
    }
}
