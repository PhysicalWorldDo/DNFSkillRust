//! HS-1 reserves eligible deployments during Virtual Rush. The second
//! input releases the holograms, paying for neither the cast nor robots twice.
use super::*;

const OPEN: &str = "mechanicRush";
const RX: &str = "rushRX";
const EZ: &str = "rushEZ";
const EX: &str = "rushEX";
const FAKE: &str = "passiveobject/common/animation/fakeexplosion.ani";
const MAIN: &str = "passiveobject/character/gunner/animation/virtualrush/hologramboomfront_00.ani";
const OTHER: &str = "passiveobject/character/gunner/animation/virtualrush/otherboom.ani";
const START: &str = "character/gunner/animation/virtualrush_explosion1.ani";
const END: &str = "character/gunner/animation/virtualrush_explosion2.ani";

fn active(w: &World) -> bool {
    w.flag(OPEN) && w.cooldown(290) > 0.
}

pub(super) fn reserve(w: &World, p: &mut Plan) -> Result<bool, &'static str> {
    let tag = match (p.request.key.id, p.request.variant) {
        (27, 0) => RX,
        (28, 0) => EZ,
        (105, 0) => EX,
        _ => return Ok(false),
    };
    if !active(w) {
        return Ok(false);
    }
    if !p.stages.is_empty() || p.autonomous.is_empty() {
        return Err("invalidRule");
    }
    p.autonomous = vec![Command::Add(tag, 1.)];
    Ok(true)
}

pub(super) fn prepare(w: &World, p: &mut Plan) -> Result<(), &'static str> {
    let req = p.request;
    if !active(w) {
        let [stage] = p.stages.as_mut_slice() else {
            return Err("invalidRule");
        };
        stage.cues.extend(
            [
                Command::Set(OPEN, 1.),
                Command::Set(RX, 0.),
                Command::Set(EZ, 0.),
                Command::Set(EX, 0.),
            ]
            .into_iter()
            .map(|op| (When::Exit, op)),
        );
        return Ok(());
    }
    let speed = 1.477;
    for motion in [START, END] {
        if w.library().motion(req.key, motion, speed).is_none() {
            return Err("missingMotion");
        }
    }
    let start = Stage::new(START)
        .rate(speed)
        .ms(270.)
        .on(When::Enter, Command::Set(OPEN, 0.));
    let mut end = Stage::new(END).rate(speed).ms(341.);
    let counts = [w.var(EZ) as usize, w.var(RX) as usize, w.var(EX) as usize];
    let n = counts.iter().sum::<usize>();
    if n > 0 {
        for clip in [FAKE, MAIN, OTHER] {
            if w.library().motion(req.key, clip, 1.).is_none() {
                return Err("missingMotion");
            }
        }
        let mut release = |spawn: Spawn| end.cues.push((When::Time(180.), spawn.into()));
        // Two RX-78 images, but a single extra collision for that skill.
        for (count, offsets) in counts.into_iter().zip([
            &[(176., 0.)][..],
            &[(143., 27.), (143., -13.)],
            &[(209., 14.)],
        ]) {
            for _ in 0..count {
                for &(x, y) in offsets {
                    release(Spawn::new(109064711, "").path(FAKE).at(x, y, 0.).life(403.));
                }
            }
        }
        release(blast(true));
        for _ in 0..n {
            release(blast(false));
        }
        for _ in 0..counts[2] {
            let key = req.key.profession().skill(105);
            let s = six_profession_catalog().find(key).ok_or("unknown")?;
            let owner = Request {
                key,
                level: s.level,
                variant: 0,
                ..req
            };
            for (i, (x, y)) in [(175., 19.), (231., 18.), (177., -10.)]
                .into_iter()
                .enumerate()
            {
                let mut child = deployment(w, owner, 60003, 8905.)?
                    .source(owner)
                    .at(x, y, 0.)
                    .on(When::Enter, Command::Local("counterSlot", (i + 1) as f64))
                    .on(When::Time(8500.), Command::Trigger("mechanicIgnite"));
                child.stage.name = "mechanicTimer".into();
                release(child);
            }
        }
    }
    p.stages = vec![start, end];
    p.free = true;
    p.cost = Cost::default();
    Ok(())
}

fn blast(main: bool) -> Spawn {
    let (id, clip, slot, at, life) = if main {
        (
            109064255,
            MAIN,
            "passiveobject/character/gunner/attackinfo/virtualrushboom.atk",
            3.,
            1325.,
        )
    } else {
        (
            109064709,
            OTHER,
            "passiveobject/character/gunner/attackinfo/virtualrushotherboom.atk",
            23.,
            575.,
        )
    };
    let mut strike = Strike::new(slot, "").pause(0.);
    strike.box6 = Some([-300., -125., 0., 600., 250., 300.]);
    strike.open = at;
    strike.close = at + 95.;
    Spawn::new(id, "")
        .path(clip)
        .at(200., 0., 0.)
        .life(life)
        .on(When::Time(at), Command::Install(strike))
}
