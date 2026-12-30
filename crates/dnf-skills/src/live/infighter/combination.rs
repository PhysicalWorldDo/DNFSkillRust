//! Heavenly Combination and Gigantic Cannon can consume another skill.
//! A buffered shortcut replaces the straight punch. The automatic Mass
//! Pistol shares the cannon's collision and has its own damage and timer.
use super::{Command, Effect, Plan, Signal, Track, Travel, When, World, damage};
use crate::live;
use crate::profile::{field, learned, record};
use dnf_catalog::six_profession_catalog;
use dnf_sim::rule::{InputAction, Request};

const QUEUED: &str = "heavenlyCombinationFollowUp";
const MASS_PISTOL: u32 = 300;

pub(super) fn pistol_rate(r: Request) -> f64 {
    // GiganticCannon static[11] is a percentage of Mass Pistol's own damage
    // and cooldown. Its miss cooldown in static[12] is already in ms.
    field(record(r.key.profession().skill(305)), 11) / 100.
}

fn available(w: &World, id: u32) -> Option<Plan> {
    if !matches!(id, 294 | 298 | MASS_PISTOL | 301) || w.cooldown(id) > 0. {
        return None;
    }
    let key = w.selection().key.profession().skill(id);
    let record = six_profession_catalog().find(key)?;
    let request = Request {
        key,
        level: *w.actor().passives.get(&id)?,
        variant: 0,
        linked: false,
        finish: false,
    };
    let p = live::prepare(w, request, record).ok()?;
    (w.has_mp(p.cost.mp)
        && (w.unlimited_cubes() || w.actor().cubes >= p.cost.cubes)
        && w.actor().hp > p.cost.hp)
        .then_some(p)
}

pub(crate) fn input(w: &World) -> Option<InputAction> {
    let t = w.active()?;
    let selected = w.selection();
    if t.skill() != 304
        || t.variant() != 2
        || t.index > 1
        || selected.linked
        || selected.finish
        || !matches!(selected.key.id, 294 | 298 | 301)
    {
        return None;
    }
    let next = available(w, selected.key.id)?;
    if next.request.level != selected.level || next.request.variant != selected.variant {
        return None;
    }
    Some(InputAction::Apply(vec![Command::Set(
        QUEUED,
        f64::from(selected.key.id),
    )]))
}

pub(super) fn cannon(w: &World, p: &mut Plan, forward: bool) -> Result<(), &'static str> {
    let [ready, attack, finish, whiff] = p.stages.as_mut_slice() else {
        return Err("invalidRule");
    };
    let skill = record(p.request.key);
    // Finish A moves at cel 3, finish B at cel 1. C06, C28, UI1C and
    // MISS74 show the entire 60-unit step between two rendered frames.
    // Rebase once so the following pose cannot undo the step.
    for stage in [&mut *finish, &mut *whiff] {
        let move_x = When::Marker("moveX");
        stage.cues.extend([
            (move_x, Command::Move([field(skill, 14), 0., 0.])),
            (move_x, Command::Rebase),
        ]);
    }
    if p.request.variant == 1 {
        let origin = w.actor().pose;
        let facing = f64::from(origin.dir);
        // static[6] and [5] are the forward and lateral acquisition ranges.
        // Use the same strength proxy as the other live lock-on skills.
        let target = w
            .targets()
            .iter()
            .filter(|b| {
                b.hp > 0
                    && b.mode != "immune"
                    && (0.0..=field(skill, 6)).contains(&((b.pose.x - origin.x) * facing))
                    && (b.pose.y - origin.y).abs() <= field(skill, 5)
            })
            .max_by_key(|b| b.start_hp)
            .ok_or("noTarget")?;
        // C03x00: keep the same 60 px retreat as the other variants.
        // The dash closes to 120 px and the moveX marker recovers 60 px.
        ready.cues.push((
            When::Exit,
            Command::Position([target.pose.x - 120. * facing, target.pose.y, origin.z]),
        ));
        for stage in [ready, attack, finish, whiff] {
            stage.reduction = field(skill, 8) / 1000.;
        }
    } else if forward {
        attack.travel = Travel::Linear(field(skill, 2));
    }
    Ok(())
}

fn mass_pistol_light(released: bool) -> Effect {
    // The 300 body markers createShockWave and createAggressiveShockWave
    // use different pivots. C03/C28 and C26 show the same two origins in
    // the linked cast. The extra light runs through the cannon's hit stop.
    let light = if released {
        Effect::new("character/priest/effect/animation/atmasspistol/aggressive/atmasspistolaggressivegiganticcannon.ani")
            .at(48., 0., 77.)
    } else {
        Effect::new("character/priest/effect/animation/atmasspistol/atmasspistolb_11.ani")
            .at(43., 0., 80.)
    };
    light.rate(1.)
}

pub(super) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    match (t.skill(), t.variant(), t.index, s) {
        (304, 2, 0, Signal::Enter) => {
            out.extend([Command::Set(QUEUED, 0.), Command::Cooldown(294, 0.)])
        }
        (304, 2, _, Signal::Interrupt) => out.push(Command::Set(QUEUED, 0.)),
        (304, 2, 1, Signal::Exit) => {
            let id = w.var(QUEUED) as u32;
            out.push(Command::Set(QUEUED, 0.));
            // Pay on the actual handoff. If the requested skill can no
            // longer be cast the ordinary third strike is still present.
            if matches!(id, 294 | 298 | 301)
                && let Some(mut next) = available(w, id)
            {
                // Keep the handoff on the request, including delayed hits.
                // Casting the same shortcut on its own never inherits it.
                next.request.linked = true;
                for stage in &mut next.stages {
                    stage.armor = true;
                }
                out.extend([Command::StopAfter, Command::FollowUp(Box::new(next))]);
            }
        }
        (304, variant, index, Signal::Contact(i)) => {
            let target = &w.targets()[i];
            // A mobile practice doll advances through its own hit
            // reaction. A second instant reposition would erase that move.
            if index < 2 && target.grabbable() && (variant == 1 || !target.is_mobile_doll()) {
                let front = t
                    .table
                    .as_ref()
                    .and_then(|a| a.inner_custom)
                    .unwrap_or(120.);
                out.push(Command::PullTarget(
                    i,
                    [t.pose.x + f64::from(t.pose.dir) * front, t.pose.y, 0.],
                ));
            }
            if variant == 1 && (target.grabbable() || target.can_hold_in_place()) {
                // WORM266/270 and GOB272 release one second after the
                // second pull. The finisher changes the hurt pose while
                // preserving that deadline on an already held target.
                let remaining = target
                    .statuses
                    .get("overpower")
                    .filter(|_| index == 2)
                    .map_or(1000., |until| until - w.now());
                out.push(Command::Status(i, "overpower", remaining));
            }
        }
        (305, 2, 0, Signal::Enter) => {
            if let Some(pistol) = available(w, MASS_PISTOL) {
                out.extend([
                    Command::Local("isUsedMassPistol", 1.),
                    Command::Cooldown(MASS_PISTOL, pistol.cost.cooldown * pistol_rate(t.request())),
                ]);
            }
        }
        (305, _, 1, Signal::Contact(_)) if t.object.is_none() => {
            // The dash makes one shockwave. Its own first frame has no
            // attack box. Bind the delayed object while the cast's choice
            // and Mass Pistol availability are still known.
            let mut light = None;
            for command in out.iter_mut() {
                if let Command::Spawn(obj) = command
                    && matches!(obj.id, 109128437 | 109135259)
                {
                    damage::bind_stage(w, t.request(), Some(obj.id), &mut obj.stage);
                    if t.variant() == 2 && t.value("isUsedMassPistol") != 0. {
                        light = Some(mass_pistol_light(obj.id == 109135259));
                        obj.stage
                            .cues
                            .push((When::Enter, Command::Local("isUsedMassPistol", 1.)));
                    }
                }
            }
            if let Some(light) = light {
                out.push(light.into());
            }
            out.push(Command::Next);
        }
        (305, 2, _, Signal::Contact(i))
            if t.value("isUsedMassPistol") != 0.
                && matches!(t.object, Some(109128437 | 109135259))
                && t.strike().is_some_and(|s| s.key == "attack") =>
        {
            // default.act and aggressive.act: the shockwave's successful
            // hit invokes its first custom ATK on that same target, with
            // skill 300 as owner. Preserve the object's target list.
            let Some(slot) = t.object.and_then(|id| w.library().object_attack(id, 1)) else {
                return;
            };
            if slot != "passiveobject/character/priest/attackinfo/atmasspistol.atk" {
                return;
            }
            let extra = Command::DirectAttack {
                target: i,
                key: "massPistol".into(),
                slot: slot.into(),
            };
            let owner = Request {
                key: t.request().key.profession().skill(MASS_PISTOL),
                level: learned(w, MASS_PISTOL),
                variant: 0,
                linked: true,
                finish: false,
            };
            out.extend([
                Command::Owner(owner),
                Command::Schedule(w.now() + w.base_step(), vec![extra]),
                Command::Owner(t.request()),
            ]);
        }
        (305, 2, 1, Signal::Exit) if t.count == 0 => {
            let miss = field(record(t.request().key), 12);
            out.push(Command::Cooldown(305, miss));
            if t.value("isUsedMassPistol") != 0. {
                out.push(Command::Cooldown(MASS_PISTOL, miss));
            }
        }
        _ => {}
    }
}
