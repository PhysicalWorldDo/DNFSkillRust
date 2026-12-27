use super::*;
use crate::profile::{field, rate, record, row};

pub(super) fn plan(w: &World, r: Request) -> Vec<Stage> {
    let m = record(r.key);
    let data = |i| field(m, i);
    let rate = rate(w, r.key);
    if r.key.id == 23 {
        let pulse = Spawn::new(20148, "")
            .strike(Strike::new("", "").pause(50.))
            .at(0., 0., 1.)
            .scale(3.3);
        // The imported phase list puts the loop on release and resolves
        // both voice slots to the same recording.
        return vec![
            Stage::new(263)
                .manual_media()
                .rate(1.)
                .ms(data(10))
                .hold(0.5, 1200.)
                .enter(Command::Voice("SM_SACRIFICE_CAST".into())),
            Stage::new(264)
                .manual_media()
                .rate((rate - 0.64).max(0.1))
                .ms(data(2))
                .enter(Command::Voice("SACRI".into()))
                .enter(Command::Buff("thirst", -1.))
                // The first update after release submits 20148. Its opening
                // ANI frame already delays contact by 100 ms.
                .at(0., pulse),
        ];
    }
    let scale = data(2) / 100.;
    let pillar = Spawn::new(20122, 2)
        .scale(scale)
        .map_hit(|s| s.pause(50.))
        .timed_frames(data(0) as u32, data(6));
    let rising = Spawn::new(20121, 1).scale(scale).map_hit(|s| s.pause(50.));
    let mut floor = Spawn::new(20120, "").scale(scale).at(0., 50., 0.);
    floor.depth = -1;
    vec![
        Stage::new(332)
            .rate(rate + 0.038)
            .ms(150.)
            .enter(pillar)
            .enter(rising)
            .enter(floor),
        Stage::new(333).rate(rate + 0.038),
    ]
}
pub(super) fn thirst(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    let r = t.request();
    match (t.object, t.index, s) {
        // While the hold freezes the pose, only Clock runs. Update resumes
        // on release (including a full charge) and owns the existing flash.
        (None, 0, Signal::Clock)
            if t.held > 0.
                && w.held("A")
                && t.value("charging") == 0.
                && t.value("charge") == 0. =>
        {
            out.extend([
                Command::Local("charging", 1.),
                Command::Voice("SACRI_LOOP".into()),
            ]);
        }
        (None, 0, Signal::Update) if t.held > 0. && t.value("charge") == 0. => {
            out.extend([
                Command::Local("charge", t.held),
                Effect::new("givebloodcharge1").attach().into(),
            ]);
        }
        (None, 1, Signal::Enter) => {
            let paid =
                (w.actor().hp as f64 * (0.01 * (1. + (t.value("charge") / 250.).floor()))) as i64;
            out.push(Command::Hp(-paid.min((w.actor().hp - 1).max(0))));
        }
        (Some(20148), _, Signal::Contact(i)) if !w.targets()[i].control_immune => {
            let skill = record(r.key);
            let duration = row(skill, r.level, 16);
            out.push(Command::Chance(
                row(skill, r.level, 17) / 1000.,
                vec![
                    Command::Status(i, "bleed", duration),
                    Command::Periodic {
                        target: i,
                        key: "attack",
                        interval: field(skill, 3),
                        delay: Some(w.dt()),
                        duration,
                    },
                ],
            ));
        }
        _ => {}
    }
}
