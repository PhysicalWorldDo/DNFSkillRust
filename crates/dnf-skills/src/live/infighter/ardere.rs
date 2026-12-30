//! The two ATArdereVehemens ACTs contain one collision animation. Each
//! destroys its object on animation end. The hit train uses object time,
//! independently of the actor's startup, own hit stops and finishing blows.
use super::{ATTACK, Command, Plan, Strike, When, World};
use crate::common::group;
use dnf_sim::rule::Spawn;

pub(super) const NORMAL: u32 = 109139853;
pub(super) const RELEASED: u32 = 109139854;

pub(super) fn prepare(w: &World, plan: &mut Plan) -> Result<(), &'static str> {
    let [stage] = plan.stages.as_mut_slice() else {
        return Err("invalidRule");
    };
    let (object, marker, key, blows): (_, _, _, &[(&'static str, &str)]) =
        match stage.motion.as_str() {
            "character/priest/atanimation/atarderevehemens_body.ani" => (
                NORMAL,
                "startMultiHit",
                "attack1",
                &[
                    ("finishHit1", "arderevehemensfinish1.atk"),
                    ("finishHit2", "arderevehemensfinish2.atk"),
                    ("finishHit3", "arderevehemensfinish3.atk"),
                    ("finishHit4", "arderevehemensfinish4.atk"),
                ],
            ),
            "character/priest/atanimation/atarderevehemensaggresive_body.ani" => (
                RELEASED,
                "aggressiveStartMultiHit",
                "AggressiveAttack2",
                &[
                    ("aggressiveFirstHit", "arderevehemensaggressivestart.atk"),
                    (
                        "aggressiveFinishHit1",
                        "arderevehemensaggressivefinish1.atk",
                    ),
                    (
                        "aggressiveFinishHit2",
                        "arderevehemensaggressivefinish2.atk",
                    ),
                    (
                        "aggressiveFinishHit3",
                        "arderevehemensaggressivefinish3.atk",
                    ),
                    (
                        "aggressiveFinishHit4",
                        "arderevehemensaggressivefinish4.atk",
                    ),
                ],
            ),
            _ => return Err("invalidRule"),
        };
    let motion = w.library().object_motion(object, 0).ok_or("invalidRule")?;
    let slot = w.library().object_attack(object, 0).ok_or("invalidRule")?;
    let (count, interval) = group::multi(w, plan.request, key);
    let hits = Spawn::new(object, "")
        .path(motion)
        .strike(Strike::new(slot, ""))
        // The five-millisecond ATK stop suspends the ACT's collision
        // clock as well as its owner. A scene timer shortens ICE222x05's
        // first-to-last interval by about 145 ms at the trial step.
        .frame_boxes()
        .pulses(count, interval)
        .on(When::Contact, Command::PauseCaster);
    stage.cues.push((When::Marker(marker), hits.into()));
    for &(tag, name) in blows {
        stage.cues.push((
            When::Marker(tag),
            Command::Install(Strike::new(format!("{ATTACK}{name}"), "")),
        ));
        if tag == "aggressiveFirstHit" {
            // The opener's ANI marker is at 420 ms. Both REDBAG224
            // and REDICE235 register contact on a subsequent pose.
            // Keep the marker itself and the four finishes unchanged.
            stage.cues.push((When::Marker(tag), Command::Defer));
        }
    }
    Ok(())
}
