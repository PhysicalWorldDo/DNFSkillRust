//! Lamos is placed by the moon, well after the caster has recovered.
//! Only the stationary-room attack sequences have been observed.
use super::*;

const HIVE: &str = "character/mage/animation/eclipsehivecast.ani";
const HAND: &str = "passiveobject/character/mage/animation/summonramos/absorb/";

pub(super) fn prepare(w: &World, plan: &mut Plan) -> Result<(), &'static str> {
    if let Some(unit) =
        w.objects().iter().map(|o| &o.track).find(|t| {
            t.stage.summon && t.object == Some(914) && t.request().key == plan.request.key
        })
    {
        // The post-landing control is a separate Eclipse Hive action.
        // A request during placement must not bypass the summon cooldown.
        if unit.value("dismissAt") > 0.
            || unit.value("eclipseAt") > 0.
            || w.now() - unit.start < 2000.
            || unit.value("cycleAt") > 0.
        {
            return Err("cooldown");
        }
        if w.library().motion(plan.request.key, HIVE, 2.291).is_none() {
            return Err("missingMotion");
        }
        let action = Stage::new(HIVE)
            .manual_media()
            .rate(2.291)
            .ms(463.)
            .enter(Command::Object(
                unit.origin.entity,
                vec![
                    Command::Local("cycleAt", w.now()),
                    Command::Local("ramosAction", 0.),
                ],
            ));
        plan.free = true;
        plan.cost = Cost::default();
        plan.rate = 2.291;
        plan.stages = vec![action];
        return Ok(());
    }
    let stage = plan.stages.first_mut().ok_or("invalidRule")?;
    let moon = stage
        .cues
        .iter_mut()
        .find_map(|(_, op)| match op {
            Command::Spawn(o) if o.id == 25706 => Some(o),
            _ => None,
        })
        .ok_or("invalidRule")?;
    moon.stage.duration = Some(6828.);
    let start = moon
        .stage
        .cues
        .iter_mut()
        .find_map(|(_, op)| match op {
            Command::Effect(fx) if fx.name.ends_with("/startmoon_28.ani") => Some(fx),
            _ => None,
        })
        .ok_or("invalidRule")?;
    start.life = Some(5738.);
    let mut unit = Spawn::new(914, "")
        .hide()
        .life(f64::INFINITY)
        .at(0., 0., -350.);
    unit.stage.summon = true;
    moon.stage.cues.push((When::Time(3496.), unit.into()));
    Ok(())
}

fn hand(t: &Track, q: Pose, back: bool) -> Spawn {
    // Lamos turns inward before the lunge. Coordinates are anchored to
    // the bag at launch, then the hand decelerates over 150 units.
    let dir = if back { 1 } else { -1 };
    let side = f64::from(dir);
    let mut moving = Effect::new(format!("{HAND}gluttonyhand_01.ani"))
        .rate(1.)
        .attach()
        .scale(0.8);
    moving.life = Some(300.);
    let mut grab = Effect::new(format!("{HAND}gluttonyhandattack_07.ani"))
        .rate(1.)
        .attach()
        .scale(0.8);
    grab.life = Some(1240.);
    let sweep = Strike::contact_only()
        .area([-142.4, -24., -25.6, 249.6, 48., 192.])
        .pulses(4, 84.)
        .window(0., 300.);
    let finish = Strike::contact_only()
        .area([-83.2, -60., -28.8, 239.2, 120., 186.4])
        .window(390., 616.);
    let mut hand = Spawn::new(25707, "")
        .hide()
        .life(1540.)
        .at(
            (q.x - t.pose.x) * side - if back { 51. } else { 24. },
            q.y - t.pose.y,
            40. - t.pose.z,
        )
        .on(When::Enter, moving)
        .on(When::Time(300.), grab)
        .strike(sweep)
        .on(When::Time(300.), Command::Install(finish));
    hand.face = Some(dir * t.pose.dir);
    for i in 0..=6 {
        let f = f64::from(i) / 6.;
        hand.waypoints
            .push((300. * f, [150. * f * (2. - f), 0., 0.]));
    }
    hand
}

pub(super) fn attack(w: &World, t: &Track, out: &mut Vec<Command>) {
    let n = t.value("ramosAction") as usize;
    let control = t.value("cycleAt");
    let back = t.pose.dir < 0;
    // A direct hit on the bag is attributed to 914. Only the hand owns
    // its four travelling hits and final grab. Branch selection and travel
    // differ between repeats, so use one complete opener in each direction.
    let (clock, times, gluttony): (f64, &[f64], &[usize]) = if control > 0. {
        (
            control,
            &[
                435., 518., 873., 1518., 1930., 3331., 3455., 3810., 4564., 4970.,
            ],
            &[],
        )
    } else if t.value("eclipseReturn") > t.value("awakened") {
        let start = t.value("eclipseReturn");
        if back {
            (
                start,
                &[
                    5692., 7275., 7379., 7887., 8533., 8942., 10553., 10672., 11026., 11579.,
                    11987., 13078.,
                ],
                &[0, 11],
            )
        } else {
            (
                start,
                &[
                    5300., 5707., 7416., 8546., 8655., 9010., 9559., 9967., 11792., 11900., 12258.,
                    12809., 13217.,
                ],
                &[2],
            )
        }
    } else if back {
        (
            t.start.max(t.value("awakened")),
            &[
                161., 1700., 2998., 3108., 3613., 4248., 4657., 6067., 6187., 6541., 7308., 7716.,
                8803.,
            ],
            &[1, 12],
        )
    } else {
        (
            t.start.max(t.value("awakened")),
            &[
                6., 808., 2100., 3228., 3342., 3695., 4245., 4659., 6441., 6550., 7050., 7696.,
                8100.,
            ],
            &[2],
        )
    };
    let Some(&due) = times.get(n) else {
        return;
    };
    if w.now() - clock < due {
        return;
    }
    out.push(Command::Local("ramosAction", (n + 1) as f64));
    let p = formation(w, t);
    let Some((i, b)) = w.targets().iter().enumerate().find(|(_, b)| {
        let q = b.pose;
        let hurt = bounds(b.hurt(), VolumeOrigin::new(q.x, q.y, q.z, 1));
        b.hp > 0
            && b.mode != "immune"
            && (p.x - q.x).abs() <= 300.
            && (hurt[1]..=hurt[4]).contains(&p.y)
            && hurt[2] <= 40.
            && hurt[5] >= 0.
    }) else {
        return;
    };
    if gluttony.contains(&n) {
        out.push(hand(t, b.pose, back).into());
    } else {
        out.push(Command::Targeted(i, Strike::contact_only()));
    }
}
