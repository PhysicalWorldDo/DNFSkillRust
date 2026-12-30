//! Dynamite Kick and its separately attributed Arc Discharge.
use super::*;

pub(super) fn seek(w: &World, p: &mut Plan) {
    let pose = w.actor().pose;
    if let Some((i, _)) = w
        .targets()
        .iter()
        .enumerate()
        .filter(|(_, q)| {
            q.hp > 0
                && q.mode != "immune"
                && (q.pose.x - pose.x).abs() <= 500.
                && (q.pose.y - pose.y).abs() <= 150.
        })
        .max_by_key(|(_, q)| {
            (
                q.hp,
                std::cmp::Reverse((q.pose.x - pose.x).hypot(q.pose.y - pose.y) as u32),
            )
        })
    {
        p.stages[0]
            .cues
            .push((When::Enter, Command::Local("kickHost", (i + 1) as f64)));
    }
}

pub(super) fn event(w: &World, t: &Track, signal: Signal<'_>, out: &mut Vec<Command>) {
    if t.variant() == 1 && t.origin.entity == 0 && t.index == 0 && signal == Signal::Travel {
        let p = t.from;
        if t.elapsed >= 159.
            && let Some(i) = (t.value("kickHost") as usize).checked_sub(1)
            && let Some(q) = w.targets().get(i)
        {
            let dir = if q.pose.x >= p.x { 1 } else { -1 };
            out.extend([
                Command::Position([q.pose.x - 100. * f64::from(dir), q.pose.y + 1., 0.]),
                Command::Face(dir),
            ]);
        } else {
            out.push(Command::Position([p.x, p.y, p.z]));
        }
    }
    if t.object != Some(109080070) {
        return;
    }
    if t.variant() == 1
        && let Signal::Contact(i) = signal
    {
        out.push(Command::Status(i, "immobile", 2000.));
    }
    // The practice room's left scenery also triggers auto-discharge
    // without a bag contact. Approximate it with the left travel limit.
    let scenery =
        signal == Signal::Update && t.elapsed >= 7. && t.pose.dir < 0 && t.pose.x - 452.4 <= 203.;
    if t.variant() == 2
        && t.value("kickArc") == 0.
        && (matches!(signal, Signal::Contact(_)) || scenery)
    {
        out.push(Command::Local("kickArc", 1.));
        out.push(Command::Set("arcEnergy", 0.));
        discharge(w, t, out);
    }
}

pub(super) fn discharge(w: &World, t: &Track, out: &mut Vec<Command>) {
    let mut source = t.request();
    source.key.id = 400;
    source.level = 1;
    source.variant = 0;
    let effect = |name: &str, y: f64, ms: f64| {
        let mut fx = Effect::new(format!(
            "character/gunner/effect/animation/arcdischarge/arcdischarge_{name}.ani"
        ))
        .at(0., y, 0.)
        .rate(1.);
        fx.life = Some(ms);
        fx
    };
    let hit = Strike::new(
        "passiveobject/character/gunner/attackinfo/arcdischarge.atk",
        "",
    )
    .pause(0.)
    .area([-430., -140., -107., 840., 280., 584.])
    .window(2., 200.);
    let unit=Spawn::new(109064779,"")
        .source(source)
        .path("passiveobject/character/gunner/animation/arcdischarge/arcdischarge_flooreffect_front_00.ani")
        .life(527.).strike(hit);
    let p = w.actor().pose;
    out.push(Command::EffectAt(p, effect("bodyeffect_00", 1., 288.)));
    let mut bottom = effect("flooreffect_bottom_00", -1., 683.);
    bottom = bottom.depth(2);
    out.push(Command::Schedule(
        w.now() + if t.skill() == 375 { 106. } else { 100. },
        vec![
            unit.into(),
            Command::Effect(effect("flooreffect_back_00", -1., 489.)),
            Command::Effect(bottom),
        ],
    ));
}
