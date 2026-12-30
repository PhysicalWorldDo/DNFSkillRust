//! Sticky Throw keeps one bottle identity through flight and detonation.
use super::*;
use dnf_sim::control::overlaps;

const ROOT: &str = "passiveobject/character/mage/animation/throwstickytrap/throwglue_";
const FX: &str = "character/mage/effect/animation/throwstickytrap/throwglue_";
const ATK: &str = "passiveobject/character/mage/attackinfo/stickytrapbottle";
const BOTTLE: [f64; 6] = [-14., -20., -50., 26., 40., 100.];
const FIRST: [f64; 6] = [-63., -40., -65., 145., 80., 131.];
const EXPANDED: [f64; 6] = [-85., -40., -82., 180., 80., 166.];

pub(super) fn prepare(p: &mut Plan) -> Result<(), &'static str> {
    let large = p.request.variant == 1;
    if large {
        p.cost.charges = 2;
        p.cost.cooldown = 15000.;
    }
    let bottle = Spawn::new(26418, "")
        .path(format!("{ROOT}bottle01.ani"))
        .rate(1.)
        .at(48., 1., 57.)
        .scale(if large { 1.5 } else { 1. })
        .life(510.);
    p.stages
        .get_mut(1)
        .ok_or("invalidRule")?
        .cues
        .push((When::Time(28.), bottle.into()));
    Ok(())
}

fn hit(w: &World, p: Pose) -> Option<usize> {
    let volume = bounds(BOTTLE, VolumeOrigin::new(p.x, p.y, p.z, p.dir));
    w.targets().iter().position(|b| {
        let q = b.pose;
        b.hp > 0
            && b.mode != "immune"
            && overlaps(
                volume,
                bounds(b.hurt(), VolumeOrigin::new(q.x, q.y, q.z, 1)),
            )
    })
}

fn flight(w: &World, t: &Track, out: &mut Vec<Command>) {
    let large = t.variant() == 1;
    let duration = if large { 405. } else { 500. };
    let f = (t.elapsed / duration).min(1.);
    let mut p = t.from;
    if large {
        // The enlarged bottle arcs past close targets without testing
        // them until it reaches the explosion point.
        p.x += (if p.dir == 1 { 197. } else { 200. }) * f * f64::from(p.dir);
        p.z += 43. * f + 268. * f * (1. - f);
    } else {
        p.x += 300. * f * f64::from(p.dir);
    }
    out.push(Command::Position([p.x, p.y, p.z]));
    let victim = if large { None } else { hit(w, p) };
    if victim.is_none() && f < 1. {
        return;
    }
    out.extend([
        Command::Rebase,
        Command::Local("burst", w.now()),
        Command::ObjectMotion(format!("{ROOT}explosion01.ani"), 1.),
        Command::Limit(785.),
    ]);
    if t.variant() == 2 {
        if let Some(i) = victim {
            out.push(Command::Local("stuck", i as f64 + 1.));
            attached(w, i, 0, out);
        }
    } else {
        // The probe that stops a flying bottle does not deal damage.
        // Only the subsequent blast installs the active attack table.
        let mut strike = Strike::new(format!("{ATK}exp.atk"), "")
            .area(FIRST)
            .pause(50.)
            .window(0., 240.);
        strike.stagger = Some(1.);
        out.push(Command::Install(strike));
    }
}

fn attached(w: &World, i: usize, n: u32, out: &mut Vec<Command>) {
    let q = w.targets()[i].pose;
    out.push(Command::Position([q.x, q.y, q.z + 111.]));
    if n > 0 {
        out.push(Command::ObjectMotion(format!("{ROOT}explosion01.ani"), 1.));
    }
    // The attack2 descriptor supplies 15 pulses at 1500 ms. Ten are
    // visible before the 14.5 s capture ends. Each causes 50 ms of stop.
    out.push(Command::Limit(if n >= 14 { 785. } else { 1600. }));
    out.push(Command::Show);
    out.push(Command::Targeted(
        i,
        Strike::new(
            if n == 0 {
                format!("{ATK}expvp2.atk")
            } else {
                format!("{ATK}exp.atk")
            },
            "",
        )
        .pause(50.),
    ));
}

fn splash(w: &World, t: &Track, i: usize, out: &mut Vec<Command>) {
    let q = w.targets()[i].pose;
    if t.variant() == 2 {
        out.push(Command::Status(i, "blind", 3000.));
        out.push(Command::Status(i, "slow", 3000.));
    } else {
        out.push(Command::Status(i, "overpower", 3000.));
    }
    let offsets = w.effect_samples::<3>();
    out.push(Command::ConsumeSamples(3));
    for (j, r) in offsets.into_iter().enumerate() {
        let p = Pose {
            x: q.x + (r * 61.).floor() - 30.,
            dir: 1,
            z: 0.,
            ..q
        };
        let mut ops = Vec::new();
        for (name, y, depth, life) in [("front", 1., 1, 1182.), ("floor", 0., 2, 1783.)] {
            let mut fx = Effect::new(format!("{FX}gluedrop_{name}.ani"))
                .at(0., y, 0.)
                .rate(1.)
                .scale(1.5)
                .depth(depth);
            fx.life = Some(life);
            ops.push(Command::EffectAt(p, fx));
        }
        out.push(Command::Schedule(w.now() + j as f64 * 1000., ops));
    }
}

pub(super) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    if let Signal::Contact(i) = s
        && t.contacts(i) == 1
    {
        splash(w, t, i, out);
    }
    if s != Signal::Update {
        return;
    }
    if t.value("burst") == 0. {
        return flight(w, t, out);
    }
    if t.variant() != 2 {
        if t.elapsed >= 60. && t.fields.is_none() {
            let p = t.pose;
            let b = bounds(
                scale_box(EXPANDED, t.scale),
                VolumeOrigin::new(p.x, p.y, p.z, p.dir),
            );
            out.push(Command::Fields(vec![b]));
        }
        return;
    }
    let Some(i) = (t.value("stuck") as usize).checked_sub(1) else {
        return;
    };
    let b = &w.targets()[i];
    if b.hp <= 0 || b.mode == "immune" {
        out.push(Command::Finish);
        return;
    }
    let q = b.pose;
    out.push(Command::Position([q.x, q.y, q.z + 111.]));
    if t.elapsed >= 1500. && t.count < 15 {
        attached(w, i, t.count, out);
    } else if t.elapsed >= 785. {
        out.push(Command::Hide);
    }
}
