//! Mecha Drop. The plane keeps its own clock. A released robot falls
//! from z=600 and pursues a target independently of subsequent actor input.
use super::*;

fn rear_time(variant: u32, i: usize, front: f64) -> f64 {
    // Units near the back of the formation can reach the bag first.
    match (variant, i) {
        (0, 0) => 4415.,
        (0, 1) => 4536.,
        (0, 2) => 4972.,
        (0, 3) => 5047.,
        (1, 2) => 4651.,
        (1, 3) => 5041.,
        (1, 5) => 5105.,
        (2, 2) => 4947.,
        (2, 3) => 4989.,
        (2, 5) => 4922.,
        (2, 6) => 4896.,
        _ => front.max(5350.) + i as f64 * 95.,
    }
}

pub(super) fn deploy(w: &World, p: &mut Plan) -> Result<(), &'static str> {
    let r = p.request;
    let v = r.variant;
    let actor = w.actor().pose;
    let dir = f64::from(actor.dir);
    let target = w
        .targets()
        .iter()
        .filter(|b| b.hp > 0 && b.mode != "immune")
        .min_by(|a, b| {
            let dist = |q: Pose| (q.x - actor.x).hypot(q.y - actor.y);
            dist(a.pose).total_cmp(&dist(b.pose))
        })
        .map(|b| b.pose);
    let rear = target.is_some_and(|b| (b.x - actor.x) * dir < 0.);
    // Representative template mixes. The slots vary between repeated casts.
    let mix = match (v, rear) {
        (0, false) => b"00100100000000110000",
        (0, true) => b"00001000103000000000",
        (1, false) => b"10100010000001000231",
        (1, true) => b"11302010000100000110",
        (2, false) => b"00110000001100001000",
        (2, true) => b"11001000101010000000",
        _ => return Err("invalidRule"),
    };
    if p.autonomous.len() != 21 {
        return Err("invalidRule");
    }
    let mut ops = p.autonomous.split_off(1);
    // Use the matching preflighted collision template even when a rear
    // deployment selects a different type of robot for the same slot.
    let template = |id| {
        ops.iter()
            .find_map(|op| {
                if let Command::Schedule(_, one) = op
                    && let [Command::Spawn(b)] = one.as_slice()
                    && b.id == id
                {
                    Some(b.clone())
                } else {
                    None
                }
            })
            .ok_or("invalidRule")
    };
    let basic = template(22222)?;
    let support = template(22227)?;
    for (i, op) in ops.drain(..).enumerate() {
        let Command::Schedule(time, _) = op else {
            return Err("invalidRule");
        };
        let index = i as f64;
        let release = if v == 2 { 1255. } else { 1253. + index * 40. };
        let at = if rear {
            rear_time(v, i, time - w.now())
        } else {
            time - w.now()
        };
        let x = -100. + index * if v == 2 { 16. } else { 22.5 };
        let y = [-50., 0., 50.][i % 3];
        let kind = u32::from(mix[i] - b'0');
        let fuse = at - release;
        let mut unit = deployment(w, r, 60014 + kind, fuse + 450.)?.at(x, y, 600.);
        unit.stage.name = "mechanicDrop".into();
        let fall = 1600.;
        unit.waypoints = vec![(0., [0.; 3]), (fall, [0., 0., -600.])];
        if let Some(b) = target {
            let dx = (b.x - actor.x) * dir - x;
            let dy = b.y - actor.y - y;
            let dist = dx.hypot(dy);
            let reach = (fuse - fall) * 0.24;
            let u = (reach / dist.max(1.)).min(1.);
            unit.waypoints.push((fuse, [u * dx, u * dy, -600.]));
            if dist <= reach + 60. {
                let mut blast = if kind == 0 {
                    basic.clone()
                } else {
                    support.clone()
                };
                blast.origin = None;
                blast.offset = [0., 0., if kind == 0 { 20. } else { 30. }];
                unit = unit.on(When::Time(fuse), Command::Spawn(blast));
            }
        }
        p.autonomous
            .push(Command::Schedule(w.now() + release, vec![unit.into()]));
    }
    Ok(())
}
