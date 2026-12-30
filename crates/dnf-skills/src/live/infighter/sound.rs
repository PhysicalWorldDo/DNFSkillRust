//! CN 56.8.12.0 body-ANI OFFSET callbacks. PLAY SOUND is already handled
//! by the shared motion clock. These marker-to-tag links are inferred from
//! the named callback, XML groups and variants; native PCM is still needed.
use super::{Command, Signal, Track, World, passive, tension};
use crate::profile::learned;

const WHIRL: &str = "INFIGHTER_F_HURRICANE_ROLL_WHIRL";

pub(super) fn cooldown(w: &World) -> &'static str {
    // K170: the third W was denied after natural release. Its isolated
    // peak matches TENSION_COOLTIME_02. Both XML groups have two 15%
    // lines and a 70% null slot. An expired key can also be silent (K155).
    if w.flag("infighterAggressive") {
        "R_INFIGHTER_F_VO_TENSION_COOLTIME"
    } else {
        "R_INFIGHTER_F_VO_COOLTIME"
    }
}

pub(super) fn event(w: &World, t: &Track, signal: Signal<'_>, out: &mut Vec<Command>) {
    if t.origin.entity != 0 {
        return;
    }
    // K48 and K52G late presses move the end of the wind with the
    // loop. Entering the uppercut also covers a jump out of the start.
    if t.skill() == 302
        && t.variant() != 2
        && t.value(WHIRL) != 0.
        && (signal == Signal::Interrupt || (signal == Signal::Enter && t.index == 2))
    {
        out.extend([Command::StopVoice(WHIRL), Command::Local(WHIRL, 0.)]);
    }
    let released = w.flag("infighterAggressive");
    if signal == Signal::Enter && t.index == 0 && released && passive::aggressive(t.skill()) {
        // The front ANI owns TENSION_CAST on frame 0. A release caused
        // later in the cast (309 VP1) cannot add it retroactively.
        // RED225 / RED231 and REDBAG224: passive 314 exempts the
        // hammer from the opening burst. Its white silhouette and
        // frame-2 swing still belong to the aggressive body ANI.
        if t.skill() != 297 || learned(w, 314) == 0 {
            tension::cast_effects(out);
        }
    }
    let Signal::Frame(frame) = signal else {
        return;
    };
    if !matches!(t.skill(), 287 | 290..=292 | 294 | 298 | 299 | 301..=304 | 307 | 308 | 312) {
        return;
    }
    // The actor visits frame zero before Enter stores ON_ENTRY. Keep the
    // same voice program through the finish even if a hit fills the gauge.
    let released = if matches!(t.skill(), 298 | 299 | 301..=303 | 307 | 308)
        && !(t.index == 0 && frame == 0)
    {
        t.value(tension::ON_ENTRY) != 0.
    } else {
        released
    };
    for marker in t.motion.markers.iter().filter(|m| m.frame == frame) {
        if let Some(key) = cue(t.skill(), &marker.tag, released) {
            out.push(Command::Voice(key.into()));
            if key == WHIRL {
                out.push(Command::Local(WHIRL, 1.));
            }
        }
    }
    // SPIRIT230/232/234/286 favor this additional CHARACTER layer at
    // frame 3, including a manual refresh of the preset. Inferred from
    // held peaks only. Loading the preset itself never plays this cue.
    if t.skill() == 299
        && t.index == 0
        && learned(w, 299) > 0
        && t.marker(frame, "apply buff").is_some()
    {
        out.push(Command::Voice("BUFF_ICON_SET".into()));
    }
}

fn cue(id: u32, marker: &str, released: bool) -> Option<&'static str> {
    // K39/K40/K41 single presses and K48 late presses favor the long
    // unpaired release voice on the opening marker. The two ordinary
    // markers still share one RG program on an unreleased cast.
    Some(match (id, marker, released) {
        // These offsets share a frame with the ANI swing or throw. The
        // XML actor program owns the random choice and any silent slot.
        (287, "play sound uppercut", _) => "R_INFIGHTER_F_VO_UPPERCUT",
        (290, "play sound screw straight", _) => "R_INFIGHTER_F_VO_SCREW_STRAIGHT",
        (291, "GrabBlowGrabSound", _) => "RG_INFIGHTER_F_VO_GRAB_BLOW_01",
        (291, "GrabBlowFinishSound", _) => "RG_INFIGHTER_F_VO_GRAB_BLOW_02",
        (292, "play sound gorgeous combination", _) => "RG_INFIGHTER_F_VO_GORGEOUS_COMBINATION_01",
        (292, "play sound gorgeous combination finish", _) => {
            "RG_INFIGHTER_F_VO_GORGEOUS_COMBINATION_02"
        }
        (294, "play sound body blow", _) => "R_INFIGHTER_F_VO_BODY_BLOW",
        (298, "play sound fake twist", false) => "R_INFIGHTER_F_VO_FAKE_TWIST",
        (298, "play sound fake twist", true) => "R_INFIGHTER_F_VO_TENSION_FAKE_TWIST",
        (299, "playBuffSound", false) => "R_INFIGHTER_F_VO_BODY_SPIRIT_BECOME_ONE",
        (299, "playBuffSound", true) => "R_INFIGHTER_F_VO_TENSION_BODY_SPIRIT_BECOME_ONE",
        // A silent first line is still a selection of Blow Shot program B.
        // Its finishing line must use the same program.
        (301, "play sound blow shot first", false) => "RG_INFIGHTER_F_VO_BLOW_SHOT_01",
        (301, "play sound blow shot finish", false) => "RG_INFIGHTER_F_VO_BLOW_SHOT_02",
        (301, "play sound blow shot first", true) => "RG_INFIGHTER_F_VO_TENSION_BLOW_SHOT_01",
        (301, "play sound blow shot finish", true) => "RG_INFIGHTER_F_VO_TENSION_BLOW_SHOT_02",
        (302, "play sound hurricane roll", true) => "R_INFIGHTER_F_VO_TENSION_HURRICANE_ROLL",
        (302, "play sound hurricane roll", false) => "RG_INFIGHTER_F_VO_HURRICANE_ROLL_01",
        (302, "play sound whirl", _) => WHIRL,
        (302, "play sound hurricane roll finish", false) => "RG_INFIGHTER_F_VO_HURRICANE_ROLL_02",
        (302, "play sound hurricane roll vp2", false) => "R_INFIGHTER_F_VO_HURRICANE_ROLL_VP2_01",
        (302, "play sound hurricane roll vp2 finish", false) => {
            "R_INFIGHTER_F_VO_HURRICANE_ROLL_VP2_02"
        }
        (302, "play sound hurricane roll vp2", true) => {
            "RG_INFIGHTER_F_VO_TENSION_HURRICANE_ROLL_VP2_01"
        }
        (302, "play sound hurricane roll vp2 finish", true) => {
            "RG_INFIGHTER_F_VO_TENSION_HURRICANE_ROLL_VP2_02"
        }
        // MISS54 and PRE58 favor one release line at DASH. MISS30 and
        // MISS52A retain the ordinary two-marker program.
        (303, "play sound hollow back", true) => "R_INFIGHTER_F_VO_TENSION_HOLLOW_BACK",
        (303, "play sound hollow back", false) => "RG_INFIGHTER_F_VO_HOLLOW_BACK_01",
        (303, "play sound hollow back finish", false) => "RG_INFIGHTER_F_VO_HOLLOW_BACK_02",
        // HAVENLY is the original spelling in audio.xml.
        (304, "play sound heavenly combination first", false) => {
            "RG_INFIGHTER_F_VO_HAVENLY_COMBINATION_ATK_01"
        }
        (304, "play sound heavenly combination second", false) => {
            "RG_INFIGHTER_F_VO_HAVENLY_COMBINATION_ATK_02"
        }
        (304, "play sound heavenly combination third", false) => {
            "RG_INFIGHTER_F_VO_HAVENLY_COMBINATION_ATK_03"
        }
        (304, "play sound heavenly combination first", true) => {
            "R_INFIGHTER_F_VO_TENSION_HAVENLY_COMBINATION_1ATK"
        }
        (304, "play sound heavenly combination second", true) => {
            "R_INFIGHTER_F_VO_TENSION_HAVENLY_COMBINATION_2ATK"
        }
        (304, "play sound heavenly combination third", true) => {
            "R_INFIGHTER_F_VO_TENSION_HAVENLY_COMBINATION_3ATK"
        }
        // The four complete envelopes distinguish the slots more
        // reliably than the isolated dash or finishing punch. BAG219
        // and ICE222 use normal on the fourth punch. RED231 opens on
        // the last frame before CHARGE. RED225B has a silent open.
        (307, "play sound imperium rage dash", false) => "RG_INFIGHTER_F_VO_IMPERIUM_RAGE_01",
        (307, "play sound imperium rage dash", true) => {
            "RG_INFIGHTER_F_VO_TENSION_IMPERIUM_RAGE_01"
        }
        (307, "play sound imperium rage normal", false) => "RG_INFIGHTER_F_VO_IMPERIUM_RAGE_02",
        (307, "play sound imperium rage open", true) => {
            "RG_INFIGHTER_F_VO_TENSION_IMPERIUM_RAGE_02"
        }
        (307, "play sound imperium rage finish", false) => "RG_INFIGHTER_F_VO_IMPERIUM_RAGE_03",
        (308, "play sound storm fist", true) => "R_INFIGHTER_F_VO_TENSION_STORM_FIST",
        (308, "play sound storm fist", false) => "RG_INFIGHTER_F_VO_STORM_FIST_01",
        (308, "play sound storm fist finish", false) => "RG_INFIGHTER_F_VO_STORM_FIST_02",
        (308, "play sound storm fist vp2", false) => "R_INFIGHTER_F_VO_STORM_FIST_VP2",
        (308, "play sound storm fist vp2", true) => "R_INFIGHTER_F_VO_TENSION_STORM_FIST_VP2",
        // Fatal Impact VP2 already has a direct UP_L on its body ANI.
        (312, "playFatalImpactDownSound", false) => "INFIGHTER_F_FATAL_IMPACT_DOWN",
        (312, "playFatalImpactUpSound", false) => "INFIGHTER_F_FATAL_IMPACT_UP",
        (312, "playFatalImpactDownSound", true) => "INFIGHTER_F_AGGRESIVE_FATAL_IMPACT_DOWN",
        (312, "playFatalImpactUpSound", true) => "INFIGHTER_F_AGGRESIVE_FATAL_IMPACT_UP",
        _ => return None,
    })
}
