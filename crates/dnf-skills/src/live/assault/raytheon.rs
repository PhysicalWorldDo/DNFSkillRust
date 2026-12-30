use super::*;

pub(super) fn event(w: &World, t: &Track, signal: Signal<'_>, out: &mut Vec<Command>) {
    if let Signal::Contact(i) = signal
        && t.variant() == 1
        && matches!(t.object, Some(30582 | 109064778))
    {
        let mut flash=Effect::new("character/gunner/effect/animation/raytheoncirt/talisman/raytheoncirttalismandebuff_00.ani").rate(1.).scale(1.34);
        flash.life = Some(1000.);
        flash.target = Some(i);
        out.extend([
            Command::Status(i, "immobile", 1900.),
            Command::Schedule(w.now() + 1895., vec![Command::Effect(flash)]),
        ]);
        return;
    }
    if t.origin.entity != 0
        || signal != Signal::Update
        || !out
            .iter()
            .any(|op| matches!(op,Command::Spawn(s)if s.id==30582))
    {
        return;
    }
    // The direct stake relay and the area explosion are mutually exclusive
    // per receiver. The stock swing earlier in the motion is independent.
    let p = t.from;
    let stake = bounds(
        [0., -40., -5., 250., 80., 180.],
        VolumeOrigin::new(p.x, p.y, p.z, p.dir),
    );
    let mut relays = Vec::new();
    out.retain(|op| !matches!(op,Command::Spawn(s)if s.id==30582));
    for (i, q) in w.targets().iter().enumerate() {
        let pos = q.pose;
        if q.hp <= 0
            || q.mode == "immune"
            || !dnf_sim::control::overlaps(
                stake,
                bounds(q.hurt(), VolumeOrigin::new(pos.x, pos.y, pos.z, 1)),
            )
        {
            continue;
        }
        let mut hit = Strike::new(-1, "").pause(0.);
        hit.direct = Some(i);
        relays.push(Spawn::new(30582, "").hide().life(10.).strike(hit).into());
        for op in &mut *out {
            if let Command::Spawn(shell) = op
                && shell.id == 109064778
                && let Some(when) = shell
                    .stage
                    .cues
                    .iter()
                    .find_map(|(when, op)| matches!(op, Command::Install(_)).then_some(*when))
            {
                shell.stage.cues.push((when, Command::Remember(i)));
            }
        }
    }
    out.splice(0..0, relays);
}
