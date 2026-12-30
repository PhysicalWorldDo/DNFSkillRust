//! Ice Wave EX has one attack list shared by the individual pillar boxes.
//! Each pillar bursts on its own clock. One manager resolves their union.
use super::*;
use crate::common::group::multi;
use dnf_sim::control::{VolumeOrigin, bounds, scale_box};
const HEAD: u32 = 109047912;
const MANAGER: u32 = 109047913;
const BLOOM: u32 = 109126666;

// Forward and lane offsets from the first pillar. The two side lanes
// start one beat later and outlast the centre lane by one beat.
type Row = [(i16, i16); 3];
const NORMAL: &[Row] = &[
    [(68, 0), (48, -12), (53, 15)],
    [(139, 0), (99, -25), (109, 29)],
    [(213, 0), (153, -39), (167, 45)],
    [(290, 0), (209, -54), (228, 60)],
    [(370, 0), (268, -70), (292, 78)],
    [(453, 0), (330, -86), (359, 95)],
    [(0, 0), (395, -103), (429, 114)],
];
const WIDE: &[Row] = &[
    [(89, 0), (62, -16), (68, 19)],
    [(181, 0), (127, -33), (139, 37)],
    [(276, 0), (195, -51), (213, 57)],
    [(374, 0), (266, -70), (290, 76)],
    [(475, 0), (340, -89), (370, 98)],
    [(579, 0), (417, -109), (453, 119)],
    [(686, 0), (497, -130), (538, 143)],
    [(796, 0), (580, -152), (626, 165)],
    [(909, 0), (665, -175), (717, 190)],
    [(0, 0), (753, -198), (811, 214)],
];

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
    // 7142 reports 154 ms adjusted casting time but leaves cel 0 at
    // 76–77 ms. The recovery is held on cel 8, after the create marker.
    a.first_delay = Some((ms * 0.5).trunc());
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
    let lanes = if t.variant() == 1 { WIDE } else { NORMAL };
    let count = lanes.len();
    let (n, ms) = multi(w, r, "attack");
    let period = field(m, 0);
    let span = count as f64 * period + (n + 1) as f64 * ms;
    let (finish, interval) = multi(w, r, "finish");
    let slot = w.library().object_attack(20132, 0).unwrap_or_default();
    let mut strike = Strike::new(slot, "finish")
        .pause(0.)
        .pulses(finish, interval);
    strike.max_contacts = Some(finish);
    let mut manager = Spawn::new(MANAGER, "")
        .from(p)
        .life(f64::INFINITY)
        .hide()
        .strike(strike)
        .scene_clock();
    manager.stage.substep_while_idle = true;
    let head = Spawn::new(HEAD, "attack")
        .from(p)
        .life(span)
        .hide()
        .pulses((span / ms).ceil() as u32, ms)
        .map_hit(|mut h| {
            h.max_contacts = Some(n);
            h
        });
    // The last side pair precedes the first explosion by about 2760 ms.
    let duration = count as f64 * period + row(m, r.level, 0) + 160.;
    let mut time = Stage::timer("icePillars", duration);
    out.extend([Command::EndTimer("icePillars"), manager.into(), head.into()]);
    let pillar = |i: usize, x: i16, y: i16| {
        let skin = if i < 5 { i } else { i - 5 };
        Spawn::new(26756 + skin as u32, "")
            .from(p)
            .at(f64::from(x), f64::from(y), 0.)
            .life(f64::INFINITY)
            .scale(row(m, r.level, 2) * size(t) / 100.)
            .on(When::Enter, Command::Local("row", i as f64))
    };
    out.push(pillar(0, 0, 0).into());
    for (i, offsets) in lanes.iter().enumerate() {
        for &(x, y) in offsets {
            if x != 0 {
                time = time.at((i + 1) as f64 * period, pillar(i + 1, x, y));
            }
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
            Some(26756..=26761) => ops.push(Command::Local(
                "breakAt",
                w.now() + o.track.value("row") * 50.,
            )),
            Some(MANAGER) => ops.push(Command::Local("exploding", 1.)),
            _ => continue,
        }
        out.push(Command::Object(o.track.origin.entity, ops));
    }
}

fn fields(w: &World, t: &Track, out: &mut Vec<Command>) {
    let siblings = || {
        w.objects()
            .iter()
            .filter(|o| o.track.origin.cast == t.origin.cast)
    };
    let explosion = t.object == Some(MANAGER);
    if explosion {
        if t.value("exploding") == 0. {
            out.push(Command::Fields(vec![]));
            return;
        }
        if !siblings().any(|o| o.track.object == Some(20132) && o.track.frame >= 0) {
            if !siblings().any(|o| matches!(o.track.object, Some(26756..=26761 | 20132))) {
                out.push(Command::Next);
            } else {
                out.push(Command::Fields(vec![]));
            }
            return;
        }
        if t.value("armed") == 0. {
            out.extend([
                Command::Local("armed", 1.),
                Command::PulseStart(w.now() - t.start),
            ]);
        }
    }
    let mut boxes = vec![];
    for o in siblings().filter(|o| {
        o.track.frame >= 0
            && if explosion {
                o.track.object == Some(20132)
            } else {
                matches!(o.track.object, Some(26756..=26761))
            }
    }) {
        let src = &o.track;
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
        (None, Signal::Frame(8)) if t.variant() != 2 => {
            out.push(Command::Limit(t.frame_start(8) + 400.));
        }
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
        (Some(26756..=26761), Signal::Update)
            if t.value("breakAt") > 0. && w.now() >= t.value("breakAt") =>
        {
            if w.actor().hp > 0 {
                out.push(
                    Spawn::new(20132, "")
                        .from(t.pose)
                        .scale(field(record(t.request().key), 4) * size(t) / 100.)
                        .into(),
                );
            }
            out.push(Command::Next);
        }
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
