use crate::profile::*;
use dnf_sim::{rule::*, world::World};

pub(crate) fn plan(w: &World, r: Request) -> Option<Vec<Stage>> {
    let s = record(r.key);
    let forward = w.x_axis() != 0;
    let slide = |i| {
        let speed = field(s, i);
        Travel::Slide {
            speed,
            duration: -1000. * speed / field(s, i + 1),
        }
    };
    let stage = match r.key.id {
        1 => Stage::new(47)
            .hit(11, 1)
            .armor()
            .travel(slide(if forward { 4 } else { 2 })),
        46 => Stage::new(48)
            .hit(12, 1)
            .travel(slide(if forward { 2 } else { 0 }))
            .frame(0, Command::Voice("FT_HAMMER_KICK".into())),
        _ => return None,
    };
    Some(vec![stage.whole()])
}
