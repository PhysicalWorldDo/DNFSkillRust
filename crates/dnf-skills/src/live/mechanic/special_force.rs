//! TX-45 has five deployments in all three forms. H1 remains behind in
//! VP1. A jump and the autonomous team keep independent clocks.
use super::*;

pub(crate) fn jump(mut r: Request) -> InputAction {
    r.key.id = 0;
    r.level = 0;
    r.variant = 0;
    let stage = Stage::new("character/gunner/animation/jump.ani").named("mechanicJump");
    let mut p = Plan::new(r, "mechanicJump", 1., vec![stage]);
    p.free = true;
    p.weapon_pause = 0.;
    InputAction::Play(p)
}

pub(in crate::live) fn travel(w: &World, t: &Track, out: &mut Vec<Command>) {
    // Seeking past the two held frames advances clip time, not jump age.
    let u = (w.now() - t.start - 100.).max(0.);
    let z = (u * (0.67 - 0.00059 * u)).max(0.);
    out.push(Command::Position([t.pose.x, t.pose.y, z]));
    if u >= 1136. && t.frame < 13 {
        out.push(Command::Seek(13));
    } else if u >= 568. && t.frame < 7 {
        out.push(Command::Seek(7));
    }
}

pub(super) fn deploy(w: &World, p: &mut Plan) -> Result<(), &'static str> {
    let mut a = w.actor().pose;
    let air = a.z > 0.;
    p.parallel = air && w.active().is_some_and(|t| t.stage.name == "mechanicJump");
    p.air = air;
    a.z = 0.;
    let dir = f64::from(a.dir);
    let distance = |b: Pose| (b.x - a.x).hypot(b.y - a.y);
    let target = w
        .targets()
        .iter()
        .filter(|b| b.hp > 0 && b.mode != "immune" && distance(b.pose) <= 1100.)
        .min_by(|u, v| distance(u.pose).total_cmp(&distance(v.pose)))
        .map(|b| b.pose);
    let rear = target.is_some_and(|b| (b.x - a.x) * dir < 0.);
    let v = p.request.variant;
    // A representative complete formation. Individual pursuit delays vary.
    // Fuse, landing offset relative to the target, facing in caster space.
    let landings = match (v, target.is_some(), air, rear) {
        (_, false, _, _) => [(8150., 0., 0., 1); 5],
        (0, _, true, _) => [
            (1655., 17., -19., 1),
            (2038., 58., 5., 1),
            (3033., 64., 3., 1),
            (609., 15., -20., 1),
            (610., -50., 10., -1),
        ],
        (1, _, true, _) => [
            (2085., 62., -1., 1),
            (3083., -61., -2., -1),
            (2101., -65., -2., -1),
            (1611., -54., 10., -1),
            (0., 0., 0., 1),
        ],
        (0, _, _, true) => [
            (2713., -57., -9., -1),
            (1588., -50., 11., -1),
            (1680., 5., 12., -1),
            (2621., 35., 11., 1),
            (2154., 19., -4., -1),
        ],
        (0, _, _, _) => [
            (2119., -53., 8., -1),
            (1597., 21., 19., 1),
            (2102., -62., -5., -1),
            (1628., 62., -10., 1),
            (601., -50., -10., -1),
        ],
        (1, _, _, true) => [
            (2546., 49., 19., 1),
            (1683., -60., 4., -1),
            (2146., -45., 3., -1),
            (2621., 35., 14., 1),
            (0., 0., 0., 1),
        ],
        (1, _, _, _) => [
            (2098., -56., 7., -1),
            (1651., 27., 17., 1),
            (1638., -57., -11., -1),
            (1583., 61., -13., 1),
            (0., 0., 0., 1),
        ],
        (2, _, _, _) => [(305., 0., 0., if rear { -1 } else { 1 }); 5],
        _ => return Err("invalidRule"),
    };
    if p.autonomous.len() != 15 {
        return Err("invalidSummon");
    }
    let mut visuals = p.autonomous.split_off(5);
    let mut team = vec![];
    for (i, op) in p.autonomous.drain(..).enumerate() {
        let Command::Schedule(_, mut parts) = op else {
            return Err("invalidSummon");
        };
        let Some(Command::Spawn(mut blast)) = parts.pop() else {
            return Err("invalidSummon");
        };
        // Use the already preflighted body pose (including H1's reversal).
        let Command::Schedule(at, ops) = &mut visuals[2 * i] else {
            return Err("invalidSummon");
        };
        let [Command::EffectAt(pose, body)] = ops.as_mut_slice() else {
            return Err("invalidSummon");
        };
        *pose = a;
        let [x, y, _] = body.offset;
        let spawn = *at;
        let (fuse, dx, dy, facing) = landings[i];
        let active = !(v == 1 && i == 4);
        let life = if active {
            fuse + 405. - (spawn - w.now())
        } else {
            15170.
        };
        let mut unit = Spawn::new(60117 + i as u32, "")
            .from(a)
            .at(x, y, 0.)
            .life(life)
            .hide();
        unit.stage.summon = true;
        unit.stage.name = "mechanicTX".into();
        if active {
            let mut origin = target.unwrap_or(a);
            origin.dir = a.dir * if i == 4 && v == 2 { -1 } else { facing };
            origin.z = 0.;
            if target.is_some() {
                origin.x += dir * dx;
                origin.y += dy;
            } else {
                origin.x += dir * x;
                origin.y += y;
            }
            blast.origin = Some(origin);
            blast.offset = [0., 0., if v == 2 { 30. } else { 20. }];
            let end = fuse - (spawn - w.now());
            unit.waypoints = vec![
                (0., [0.; 3]),
                (end, [(origin.x - a.x) * dir - x, origin.y - a.y - y, 0.]),
            ];
            team.push(Command::Schedule(
                w.now() + fuse,
                vec![Command::Spawn(blast)],
            ));
        }
        team.push(Command::Schedule(spawn, vec![unit.into()]));
    }
    for op in &mut visuals {
        if let Command::Schedule(_, list) = op {
            for cmd in list {
                if let Command::EffectAt(origin, _) = cmd {
                    *origin = a;
                }
            }
        }
    }
    p.autonomous = team;
    p.autonomous.extend(visuals);
    Ok(())
}
