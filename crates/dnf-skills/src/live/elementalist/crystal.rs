//! The expanding crystal owns the detonation, even after the mage moves.
use super::*;

const DIR: &str = "passiveobject/character/mage/animation/crystalofovermind";
pub(super) fn prepare(w: &World, p: &mut Plan) {
    if p.request.variant == 1
        && let Some(field) = w.objects().iter().map(|o| &o.track).find(|t| {
            t.stage.name == "transcendentCrystal"
                && t.variant() == 1
                && t.value("detonated") == 0.
                && t.value("detonateRequest") == 0.
        })
    {
        p.free = true;
        p.cost = Cost::default();
        p.stages.clear();
        p.autonomous.push(Command::Object(
            field.origin.entity,
            vec![Command::Local("detonateRequest", 1.)],
        ));
        return;
    }
    for (_, op) in &mut p.stages[1].cues {
        if let Command::Spawn(u) = op
            && matches!(u.id, 26501 | 109127728)
        {
            u.stage.name = "transcendentCrystal".into();
            for (_, cue) in &mut u.stage.cues {
                if let Command::Effect(fx) = cue
                    && fx.name.ends_with("_loop.ani")
                {
                    fx.bound = true;
                }
            }
        }
    }
}

pub(super) fn update(t: &Track, out: &mut Vec<Command>) {
    if t.value("detonated") != 0.
        || (t.elapsed < t.limit - 100. && t.value("detonateRequest") == 0.)
    {
        return;
    }
    let vp = t.variant();
    let (id, folder, slot) = if vp == 2 {
        (109127729, "vp", "crystalofovermindvp")
    } else {
        (26502, "finish/front", "crystalofovermind")
    };
    let mut hit = Strike::new(
        format!("passiveobject/character/mage/attackinfo/{slot}.atk"),
        "",
    )
    .pause(0.);
    hit.open = 200.;
    hit.close = 440.;
    hit.stagger = Some(1.);
    hit.box6 = Some([-275., -100., -132., 550., 200., 650.]);
    let mut finish = Spawn::new(id, "")
        .from(t.pose)
        .path(format!(
            "{DIR}/{folder}/crystalofovermind_finish_front_00.ani"
        ))
        .scale(if vp == 1 { 1.5 } else { 1. })
        .life(1584.)
        .strike(hit);
    if vp == 2 {
        let mut back = Effect::new(format!("{DIR}/vp/crystalofovermind_finish_back_00.ani"))
            .behind()
            .attach();
        back.life = Some(1365.);
        finish = finish.on(When::Enter, back);
    }
    out.extend([
        Command::Local("detonated", 1.),
        Command::Limit(t.elapsed + 100.),
        finish.into(),
    ]);
}
