//! Eclipse Fall commandeers Lamos without replacing her summon.
use super::*;

pub(super) fn prepare(w: &World, plan: &mut Plan) -> Result<(), &'static str> {
    let key = plan.request.key.profession().skill(96);
    let unit = w
        .objects()
        .iter()
        .map(|o| &o.track)
        .rfind(|t| {
            t.stage.summon && t.object == Some(914) && t.request().key == key
            && t.value("dismissAt") == 0. && t.value("eclipseAt") == 0.
            // The first affirmative eligibility sample follows the
            // placement by 764–771 ms. Earlier requests were not consumed.
            && w.now() - t.start >= 767.
        })
        .ok_or("missingLead")?;
    let [cast, shoot] = plan.stages.as_mut_slice() else {
        return Err("invalidRule");
    };
    cast.cues.push((
        When::Enter,
        Command::Object(
            unit.origin.entity,
            vec![
                Command::Local("eclipseAt", w.now()),
                Command::Local("eclipseStep", 0.),
                Command::Local("cycleAt", 0.),
            ],
        ),
    ));
    let mut light = Effect::new("character/mage/effect/animation/ramos/mealcasteffect_08.ani")
        .rate(1.)
        .at(0., 1., 0.);
    light.life = Some(1064.);
    shoot.cues.push((When::Enter, light.into()));
    // Only the summoner's brief, forward-facing signal uses this box.
    shoot.cues.push((
        When::Enter,
        Command::Install(
            Strike::contact_only()
                .area([-20., -18., 11., 101., 36., 70.])
                .window(40., 182.),
        ),
    ));
    Ok(())
}

// The fifth bite and the first eclipse pulse can occur on the same tick.
// Use separate contact resolutions even though both belong to one order.
pub(super) fn attack(w: &World, t: &Track, out: &mut Vec<Command>) {
    let start = t.value("eclipseAt");
    let age = w.now() - start;
    let mut n = t.value("eclipseStep") as usize;
    let times = [
        910., 1222., 1531., 1839., 2147., 2456., 2458., 2557., 2657., 2756., 2857., 2958., 3058.,
        4267.,
    ];
    if age >= if w.targets().is_empty() { 5056. } else { 5150. } {
        out.push(Command::Local("eclipseAt", 0.));
        out.push(Command::Local("eclipseReturn", start));
        out.push(Command::Local("ramosAction", 0.));
        return;
    }
    while n < times.len() && age >= times[n] {
        let p = formation(w, t);
        for (i, b) in w.targets().iter().enumerate() {
            let q = b.pose;
            let hurt = bounds(b.hurt(), VolumeOrigin::new(q.x, q.y, q.z, 1));
            if b.hp > 0
                && b.mode != "immune"
                && (q.x - p.x).abs() <= 300.
                && (hurt[1]..=hurt[4]).contains(&p.y)
                && hurt[2] <= 40.
                && hurt[5] >= 0.
            {
                out.push(Command::Targeted(i, Strike::contact_only()));
            }
        }
        n += 1;
        out.push(Command::Local("eclipseStep", n as f64));
    }
}
