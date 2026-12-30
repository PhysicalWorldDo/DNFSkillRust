//! Moonshade. The ground field runs on its own hit-stopped clock.
//! The travelling option instead clears its target set every half second.
use super::*;

const ROOT: &str = "passiveobject/character/mage/animation/moonshadow/";
const FX: &str = "character/mage/effect/animation/moonshadow/";
const INFECTION: &str = "moonshadeInfection";
const STACKS: &str = "moonshadeCharges";
const OPEN: f64 = 260.;

pub(super) fn prepare(w: &World, p: &mut Plan) -> Result<(), &'static str> {
    let launch = p.stages.get_mut(1).ok_or("invalidRule")?;
    let at = When::Time(98.);
    if p.request.variant == 1 {
        launch.cues.push((at, Command::Buff(INFECTION, 15000.)));
        launch.cues.push((at, Command::Set(STACKS, 30.)));
        return Ok(());
    }
    let follow = p.request.variant == 2;
    let dx = if follow { 0. } else { 200. };
    let mut falling = Effect::new(format!("{FX}moonshadow_start_falling_normal.ani"))
        .at(dx, 0., 0.)
        .rate(1.);
    falling.life = Some(722.);
    launch.cues.push((at, falling.into()));
    let mut floor = Spawn::new(25527, "")
        .hide()
        .at(dx, 0., 0.)
        .on(When::Enter, layer("moonshadow_start_ground_normal", 5.))
        .on(
            When::Time(5.),
            layer("moonshadowvpfloorstart_00", OPEN - 5.),
        )
        .on(When::Enter, Command::PulseStart(OPEN));
    if follow {
        launch
            .cues
            .push((at, Command::Buff("moonshadeGuard", 45000.)));
        let mut strike = Strike::new(
            "passiveobject/character/mage/attackinfo/moonshadownewexplosionvp2.atk",
            "",
        )
        .pause(0.)
        .pulses(20, 500.)
        .window(OPEN, OPEN + 10000.)
        .area([-396., -65., -110., 791., 130., 217.]);
        strike.stagger = Some(1.5);
        floor = floor
            .follow()
            .life(OPEN + 10505.)
            .on(When::Time(OPEN), layer("moonshadowvpfloorloop_00", 10000.))
            .on(
                When::Time(OPEN + 10000.),
                layer("moonshadowvpfloorend_00", 505.),
            )
            .strike(strike);
    } else {
        let strike = Strike::new(
            "passiveobject/character/mage/attackinfo/moonshadownewexplosion.atk",
            "",
        )
        .pause(50.)
        .pulses(15, 100.)
        .window(OPEN, OPEN + 1500.)
        .area([-210., -65., -75., 425., 130., 143.])
        .then(Command::PauseLayers(50.));
        floor = floor
            .life(OPEN + 2465.)
            .on(
                When::Time(OPEN),
                layer("moonshadow_loop_ground_normal", 1500.),
            )
            .on(
                When::Time(OPEN + 1500.),
                layer("moonshadow_end_ground_normal", 965.),
            )
            .strike(strike);
        // Fourteen independent draws after the first pulse, each using
        // a different cell in the 15-column layout, even on a miss.
        let mut columns: Vec<_> = (0..15).collect();
        let mut rng = w.effect_sequence();
        for i in 1..=14 {
            let mut sample = |n: usize| (rng.next().unwrap() * n as f64).floor() as usize;
            let column = columns.swap_remove(sample(columns.len()));
            let mut fx = Effect::new(format!("{FX}moonshadow_expl_normal.ani"))
                .rate(1.)
                .at(
                    f64::from(column * 16 - 125),
                    sample(10) as f64 - 5.,
                    sample(100) as f64 + 10.,
                );
            fx.life = Some(803.);
            fx.face = Some(w.actor().pose.dir);
            floor = floor.on(When::Time(OPEN + 100. * f64::from(i)), fx);
        }
        launch.cues.push((at, Command::ConsumeSamples(42)));
    }
    launch.cues.push((at, floor.into()));
    Ok(())
}

fn layer(name: &str, life: f64) -> Effect {
    let mut fx = Effect::new(format!("{ROOT}{name}.ani")).rate(1.).attach();
    fx.life = Some(life);
    fx
}

// VP1 belongs to the summoner's original cast. Count actual accepted
// contacts, including summoned projectiles, even after the HUD drains events.
// No phantom hit is inserted for a room object absent from this scene.
pub(crate) fn infection(
    w: &World,
    t: &Track,
    target: usize,
) -> Option<(&'static str, Vec<Command>)> {
    let buff = w.buffs().get(INFECTION)?;
    if t.object.is_none() || t.skill() == 94 || w.var(STACKS) < 1. || w.now() >= buff.until {
        return None;
    }
    let infected = |unit: &Track| {
        unit.stage.summon
            && unit.start <= buff.start
            && unit.origin.cast == t.origin.cast
            && unit.request().key == t.request().key
    };
    if !infected(t) && !w.objects().iter().any(|o| infected(&o.track)) {
        return None;
    }
    let [x, z] = w.effect_samples();
    let mut fx = Effect::new(format!(
        "{ROOT}talisman/moonshadow_expl_normal_talisman.ani"
    ))
    .rate(1.)
    .at((x * 30.).floor() - 15., 1., 96. + (z * 30.).floor());
    fx.life = Some(805.);
    let q = Pose {
        dir: 1,
        z: 0.,
        ..w.targets()[target].pose
    };
    let hit = Spawn::new(30582, "")
        .hide()
        .life(10.)
        .strike(Strike::contact_only())
        .lock(target);
    Some((
        INFECTION,
        vec![
            Command::Add(STACKS, -1.),
            Command::ConsumeSamples(2),
            Command::EffectAt(q, fx),
            hit.into(),
        ],
    ))
}
