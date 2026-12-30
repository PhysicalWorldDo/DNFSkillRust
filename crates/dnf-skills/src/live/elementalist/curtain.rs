//! Elemental Curtain. The field, rather than the caster's current pose,
//! supplies the position and scale of the delayed shatter.
use super::*;
use dnf_sim::control::overlaps;

const DIR: &str = "passiveobject/character/mage/animation/elementalcurtain/elementalcurtain_";

pub(super) fn prepare(w: &World, p: &mut Plan) {
    if p.request.variant != 1 {
        return;
    }
    if let Some(field) = w.objects().iter().map(|o| &o.track).find(|t| {
        t.object == Some(26416)
            && t.variant() == 1
            && t.value("shattered") == 0.
            && t.value("finishRequest") == 0.
    }) {
        p.free = true;
        p.cost = Cost::default();
        p.stages.clear();
        p.autonomous.push(Command::Object(
            field.origin.entity,
            vec![Command::Local("finishRequest", 1.)],
        ));
    }
}

fn area(t: &Track) -> [f64; 6] {
    let p = t.pose;
    bounds(
        scale_box([-212., -66., 0., 424., 132., 246.], t.scale),
        VolumeOrigin::new(p.x, p.y, p.z, p.dir),
    )
}

pub(crate) fn guard(w: &World, amount: i64, out: &mut Vec<Command>) -> i64 {
    let p = w.actor().pose;
    let inside = w.objects().iter().map(|o| &o.track).any(|t| {
        if t.object != Some(26416) || t.variant() != 2 || t.value("shattered") != 0. {
            return false;
        }
        let b = area(t);
        (b[0]..=b[3]).contains(&p.x) && (b[1]..=b[4]).contains(&p.y) && (b[2]..=b[5]).contains(&p.z)
    });
    if !inside {
        return amount;
    }
    if !w.has("superArmor") {
        out.push(Command::Buff("superArmor", 1.));
    }
    amount / 2
}

pub(super) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    if let Signal::Contact(i) = s {
        let (clip, life) = if t.object == Some(26417) {
            ("finishhit", 645.)
        } else {
            ("hit", 325.)
        };
        let mut fx = Effect::new(format!("{DIR}{clip}.ani"));
        fx.target = Some(i);
        fx.life = Some(life);
        out.push(fx.into());
        return;
    }
    if s != Signal::Update || t.object != Some(26416) || t.value("shattered") != 0. {
        return;
    }
    let duration = if t.variant() == 1 { 5000. } else { 3000. };
    if t.elapsed >= duration || t.value("finishRequest") != 0. {
        let mut hit = Strike::new(
            "passiveobject/character/mage/attackinfo/elementalcurtainexp.atk",
            "",
        )
        .pause(20.);
        hit.box6 = Some([-220., -66., -96., 440., 132., 403.]);
        hit.open = 324.;
        hit.close = 592.;
        hit.stagger = Some(1.);
        let finish = Spawn::new(26417, "")
            .path(format!("{DIR}auroraend_broken.ani"))
            .scale(t.scale)
            .life(1044.)
            .strike(hit);
        out.extend([
            Command::Close,
            Command::Local("shattered", 1.),
            Command::Limit(t.elapsed + 642.),
            finish.into(),
        ]);
        return;
    }
    if t.variant() == 1 {
        let field = area(t);
        for (i, target) in w.targets().iter().enumerate() {
            let p = target.pose;
            if overlaps(
                field,
                bounds(target.hurt(), VolumeOrigin::new(p.x, p.y, p.z, 1)),
            ) {
                // Refresh only while inside. Leaving or detonating the field
                // lets the control expire without releasing unrelated grabs.
                out.extend([
                    Command::Status(i, "overpower", 2. * w.dt()),
                    Command::Status(i, "slow", 2. * w.dt()),
                ]);
            }
        }
    }
}
