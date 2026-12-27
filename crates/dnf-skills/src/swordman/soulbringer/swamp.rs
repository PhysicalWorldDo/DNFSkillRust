use super::*;
use crate::common::area::gather;
pub(super) fn plan(w: &World, r: Request) -> Vec<Stage> {
    if r.variant == 2 {
        return vec![
            Stage::new(393),
            Stage::new(394).hold(0.4, 1500.),
            Stage::new(395).enter(Command::Trigger("swamp")),
        ];
    }
    vec![
        Stage::new(187)
            .rate((rate(w, r.key) * 100.).floor() / 100.)
            .on(
                When::Marker("CreateTombStoneSwamp"),
                Command::Trigger("swamp"),
            ),
    ]
}
pub(super) fn trigger(w: &World) -> Option<InputAction> {
    let a = w
        .objects()
        .iter()
        .find(|o| o.track.object == Some(26699) && o.track.variant() != 2)?;
    Some(InputAction::Apply(vec![Command::Object(
        a.track.origin.entity,
        vec![Command::Trigger("explode")],
    )]))
}
pub(super) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    let r = t.request();
    let d = |i| field(record(r.key), i);
    match (t.object, s) {
        (None, Signal::Trigger("swamp")) => {
            let axis = w.x_axis() * t.pose.dir;
            let x = if r.variant == 2 {
                110. + axis as f64 * 125.
            } else {
                match axis {
                    1 => d(9),
                    -1 => d(10),
                    _ => 0.,
                }
            };
            let life = if r.variant == 2 { 1000. } else { d(7) };
            out.push(Spawn::new(26699, "").x(x).life(life).depth(-1).into());
            for i in 0..d(0) as u32 {
                let a = (d(3) + i as f64 * 360. / d(0)).to_radians();
                let mut e = Effect::new("tombstonestart_03").rate(1.).at(
                    x + t.pose.dir as f64 * (d(2) * a.cos()).trunc(),
                    (d(2) * a.sin() / 3.).trunc(),
                    0.,
                );
                e.face = Some(1);
                out.push(e.into());
            }
            out.push(
                Effect::new("groundstart_00")
                    .depth(-3)
                    .rate(1.)
                    .at(x, 0., 0.)
                    .into(),
            );
        }
        (Some(26699), Signal::Update) => {
            if w.now() - t.start >= t.limit {
                out.push(Command::Trigger("explode"));
            } else {
                gather(w, out, t.pose.x, t.pose.y, d(5), 700.);
            }
        }
        (Some(26699), Signal::Trigger("explode")) if t.value("exploded") == 0. => {
            out.extend([
                Command::Local("exploded", 1.),
                Command::Finish,
                Spawn::new(26700, "attack")
                    .from(t.pose)
                    .scale(d(8) / 100. * if r.variant == 2 { 1.4 } else { 1. })
                    .into(),
            ]);
            if r.variant == 1 {
                out.push(Command::Buff("swamp", d(14)));
            }
        }
        (Some(26700), Signal::Enter) => out.push(
            Effect::new("explosionground_00")
                .depth(-3)
                .scale(t.scale)
                .into(),
        ),
        _ => {}
    }
}
