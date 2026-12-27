//! Ice Wave EX has one attack list shared by the individual pillar boxes.
//! The manager uses the explosion's current frame at every pillar position.
use super::*;
use crate::common::group::multi;
use dnf_sim::control::{VolumeOrigin, bounds, scale_box};
const HEAD: u32 = 109047912;
const MANAGER: u32 = 109047913;
const BLOOM: u32 = 109126666;

pub(super) fn plan(r: Request, ms: f64) -> Vec<Stage> {
    if r.variant == 2 {
        return vec![
            Stage::new(380)
                .frame(4, Effect::new("icewaveexcpbody_weapon").rate(1.))
                .frame(
                    4,
                    Effect::new("icewaveexcpeffect_00").rate(1.).at(76., 0., 0.),
                ),
        ];
    }
    let mut a = Stage::new(273);
    a.first_delay = Some(ms);
    vec![a]
}
fn size(t: &Track) -> f64 {
    if t.variant() == 1 { 1.3 } else { 1. }
}

fn create(w: &World, t: &Track, at: &[f64], out: &mut Vec<Command>) {
    let r = t.request();
    let m = record(r.key);
    let mut p = t.pose;
    p.x += p.dir as f64 * at[0];
    p.y += at[1];
    p.z += at[2];
    let count = row(m, r.level, 1) as u32 + if t.variant() == 1 { 3 } else { 0 };
    let (n, ms) = multi(w, r, "attack");
    let period = field(m, 0);
    let span = (count - 1) as f64 * period + (n + 1) as f64 * ms;
    let (finish, interval) = multi(w, r, "finish");
    let slot = w.library().object_attack(20132, 0).unwrap_or_default();
    let manager = Spawn::new(MANAGER, "")
        .from(p)
        .life(f64::INFINITY)
        .hide()
        .strike(
            Strike::new(slot, "finish")
                .pause(0.)
                .pulses(finish, interval),
        )
        .scene_clock();
    let head = Spawn::new(HEAD, "attack")
        .from(p)
        .life(span)
        .hide()
        .pulses((span / ms).ceil() as u32, ms)
        .map_hit(|mut h| {
            h.max_contacts = Some(n);
            h
        });
    let mut time =
        Stage::timer("icePillars", row(m, r.level, 0)).enter(Command::Position([p.x, p.y, p.z]));
    out.extend([Command::EndTimer("icePillars"), manager.into(), head.into()]);
    for i in 0..count {
        let step = i.div_ceil(3) as f64;
        let lane = if i == 0 {
            0.
        } else {
            ((i - 1) % 3) as f64 - 1.
        };
        let cell = Spawn::new(26756 + i % 6, "")
            .from(p)
            .at(step * 85., step * 42. * lane, 0.)
            .life(f64::INFINITY)
            .scale(row(m, r.level, 2) * size(t) / 100.);
        if i == 0 {
            out.push(cell.into());
        } else {
            time = time.at(i as f64 * period, cell);
        }
    }
    out.push(time.timeline());
}

fn detonate(w: &World, t: &Track, out: &mut Vec<Command>) {
    for o in w
        .objects()
        .iter()
        .filter(|o| o.track.origin.cast == t.origin.cast)
    {
        let mut ops = vec![];
        match o.track.object {
            Some(HEAD | MANAGER | 26756..=26761) if w.actor().hp <= 0 => ops.push(Command::Next),
            Some(HEAD) => ops.push(Command::Next),
            Some(26756..=26761) => tail(w, &o.track, 2, &mut ops),
            Some(MANAGER) => ops.push(Command::Local("exploding", 1.)),
            _ => continue,
        }
        out.push(Command::Object(o.track.origin.entity, ops));
    }
    if w.actor().hp > 0 {
        out.push(
            Spawn::new(20132, "")
                .from(t.pose)
                .scale(field(record(t.request().key), 4) * size(t) / 100.)
                .into(),
        );
    }
}

fn fields(w: &World, t: &Track, out: &mut Vec<Command>) {
    let siblings = || {
        w.objects()
            .iter()
            .filter(|o| o.track.origin.cast == t.origin.cast)
    };
    let explosion = if t.object == Some(MANAGER) {
        if t.value("exploding") == 0. {
            out.push(Command::Fields(vec![]));
            return;
        }
        let Some(o) = siblings().find(|o| o.track.object == Some(20132)) else {
            out.push(Command::Next);
            return;
        };
        if w.now() < o.ready {
            out.push(Command::Fields(vec![]));
            return;
        }
        if t.value("armed") == 0. {
            out.extend([
                Command::Local("armed", 1.),
                Command::PulseStart(w.now() - t.start),
                Command::Limit(t.elapsed + o.track.limit),
            ]);
        }
        Some(&o.track)
    } else {
        None
    };
    let mut boxes = vec![];
    for o in
        siblings().filter(|o| matches!(o.track.object, Some(26756..=26761)) && o.track.frame >= 0)
    {
        let src = explosion.unwrap_or(&o.track);
        if let Some(fr) = src.motion.clock.frames.get(src.frame.max(0) as usize) {
            let p = o.track.pose;
            let origin = VolumeOrigin::new(p.x, p.y, p.z, p.dir);
            boxes.extend(
                fr.attack_boxes
                    .iter()
                    .map(|b| bounds(scale_box(b.map(f64::from), src.scale), origin)),
            );
        }
    }
    out.push(Command::Fields(boxes));
}

fn flower(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    match s {
        Signal::Enter => {
            if let Some(m) = t.motion.markers.iter().find(|m| m.tag == "Explosion") {
                let at = t.frame_start(m.frame as usize);
                out.extend([Command::Local("explosion", at), Command::PulseStart(at)]);
            }
        }
        Signal::Clock
            if t.frame == 2
                && w.now() - t.start < t.frame_start(2) + 2000.
                && t.elapsed + w.dt() >= t.value("explosion") =>
        {
            out.push(Command::ClockAt(t.elapsed - w.dt()));
        }
        Signal::Frame(3) => {
            for ring in 0..6 {
                let radius = (120 + 70 * ring) as f64;
                for i in 0..6 {
                    let angle = ((55 + ring * 10 + i * 60) as f64).to_radians();
                    let dx = (radius * angle.cos()).trunc() * t.pose.dir as f64;
                    let dy = (0.29 * radius * angle.sin()).trunc();
                    out.push(
                        Effect::new("newicewaveexfinish_bottom")
                            .depth(-3)
                            .rate(1.)
                            .at(dx, dy, 0.)
                            .into(),
                    );
                }
            }
        }
        Signal::Contact(i) => out.push(Command::Status(i, "freeze", 1100.)),
        _ => {}
    }
}
pub(super) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    match (t.object, s) {
        (None, Signal::Frame(f)) => {
            if let Some(at) = t.marker(f, "createIceWaveExPassiveObject") {
                create(w, t, at, out);
            }
            if let Some(at) = t.marker(f, "Create Sword") {
                let (n, ms) = multi(w, t.request(), "finish");
                out.push(
                    Spawn::new(BLOOM, "finish")
                        .x(at[0])
                        .depth(-3)
                        .frame_boxes()
                        .pulses(n, ms)
                        .into(),
                );
            }
        }
        (None, Signal::Exit) if t.stage.name == "icePillars" => detonate(w, t, out),
        (Some(BLOOM), _) => flower(w, t, s, out),
        (Some(HEAD | MANAGER), Signal::Update) => fields(w, t, out),
        (Some(HEAD), Signal::Contact(i)) => {
            let r = t.request();
            let val = |c| row(record(r.key), r.level, c);
            let freeze = Command::Status(i, "freeze", val(6));
            out.push(if val(4) >= 1000. {
                freeze
            } else {
                Command::Chance(val(4) / 1000., vec![freeze])
            });
        }
        (Some(20132), Signal::Enter) => {
            out.push(Effect::new("newicewaveexfinishbottom_00").depth(-3).into());
            if learned(w, 230) > 0 {
                out.push(Effect::new("newicewaveexfinish_lightning_00").into());
            }
        }
        _ => {}
    }
}
