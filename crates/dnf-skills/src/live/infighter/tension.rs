//! Tension (285) and Incomplete Combustion (310). Gauge values are the
//! client's native hundredths. Never round each hit to the displayed integer.
use super::{Command, Signal, Track, World, passive, split};
use crate::profile::{field, learned, record};
use dnf_catalog::SkillKey;
use dnf_sim::rule::Request;

const VALUE: &str = "infighterTension";
const MAX: &str = "infighterTensionMax";
const RELEASED: &str = "infighterAggressive";
const NEXT: &str = "infighterTensionNext";
const SPENT: &str = "infighterTensionSpent";
const SPEND_START: &str = "infighterTensionSpendStart";
const DEADLINE: &str = "infighterTensionDeadline";
const BUFFER: &str = "infighterBufferMs";
const START: &str = "infighterReleaseStart";
const END: &str = "infighterReleaseEnd";
const WARNING_START: &str = "infighterTensionWarningStart";
pub(super) const ON_ENTRY: &str = "infighterAggressiveCast";

fn tension(index: usize) -> f64 {
    field(record(SkillKey::new(14, 5, 285)), index)
}

fn combustion(w: &World, index: usize) -> f64 {
    if learned(w, 310) == 0 {
        return 0.;
    }
    field(record(SkillKey::new(14, 5, 310)), index)
}

fn interval() -> f64 {
    record(SkillKey::new(14, 5, 285)).manifest["const"][10]
        .as_f64()
        .expect("Tension time base")
}

pub(crate) fn init(w: &World) -> Vec<Command> {
    if learned(w, 285) == 0 {
        return vec![];
    }
    vec![
        Command::Set(MAX, tension(10)),
        Command::Set(BUFFER, tension(8)),
        Command::Set(VALUE, combustion(w, 0)),
        Command::Set(NEXT, interval()),
    ]
}

fn burst(clip: &str, depth: i32) -> Command {
    // These are independent ANI clocks. A 309 impact can freeze its
    // owner, and a passive pulse can start the burst with no cast.
    let mut effect = super::Effect::new(format!(
        "character/priest/effect/animation/attension/attension{clip}.ani"
    ));
    effect.depth = depth;
    effect.rate = Some(1.);
    effect.into()
}

pub(super) fn cast_effects(out: &mut Vec<Command>) {
    out.extend([burst("skilluseback_00", -1), burst("skillusefront_03", 1)]);
}

fn release(w: &World, out: &mut Vec<Command>) {
    out.extend([
        Command::Set(VALUE, w.var(MAX)),
        Command::Set(RELEASED, 1.),
        // A cast on the first input may start at t=0. The release flag,
        // not a nonzero timestamp, selects the live HUD animation.
        Command::Set(START, w.now()),
        Command::Set(WARNING_START, 0.),
        Command::Set(END, 0.),
        Command::Buff("superArmor", -1.),
        burst("fullchargebottom_00", -2),
        burst("fullchargeback_00", -1),
        // PLAY SOUND on frame zero is the sole source of TENSION.
        // BAG260x00: the ignition first covers the pole; the following
        // Accel Drive hits pass behind it (also C53x00).
        burst("fullchargefront_08", 2),
    ]);
}

fn gain(w: &World, amount: f64, out: &mut Vec<Command>) {
    if amount <= 0. {
        return;
    }
    let current = w.var(VALUE);
    let next = current + amount;
    if next < w.var(MAX) {
        // K02 79 -> 81 and K09 78 -> 80 both light the gold ring. New
        // contacts above that threshold do not restart the first flash.
        if current < 8000. && next >= 8000. {
            out.push(Command::Set(WARNING_START, w.now()));
        }
        out.push(Command::Set(VALUE, next));
    } else {
        release(w, out);
    }
}

// skill/atpriest/TensionGaugeInfo.etc per settled hit. TensionGaugeRateInfo.etc
// directs Storm Fist and Fatal Impact to their own static rate columns.
// Their respective first and second VP raise those rates by 50% and 200.
fn amount(r: Request) -> f64 {
    match r.key.id {
        // K03 held X advances the integer HUD on blows 10, 20 and 30.
        // Ordinary hits have no skill row in TensionGaugeInfo.etc.
        174 => tension(9),
        286 => 94.,
        287 | 289 | 298 => 75.,
        290..=292 => 63.,
        293 => 150.,
        294 => 225.,
        295 => 60.,
        297 => 357.,
        300 => 595.,
        301 => 71.,
        302 => 40.,
        303 => 86.,
        304 => 179.,
        305 | 309 => 714.,
        307 => 255.,
        308 => {
            let base = field(record(r.key), 8);
            58. * base * if r.variant == 1 { 1.5 } else { 1. } / 100.
        }
        311 | 315 => 238.,
        312 => {
            let base = field(record(r.key), 11);
            let rate = if r.variant == 2 { base + 200. } else { base };
            238. * rate / 100.
        }
        313 => 74.,
        316 => 1400.,
        _ => 0.,
    }
}

pub(crate) fn hit(w: &World, r: Request, out: &mut Vec<Command>) {
    if w.actor().hp > 0 && w.flag(MAX) && !w.flag(RELEASED) {
        gain(w, amount(r), out);
    }
}

pub(super) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    if t.origin.entity != 0 || t.index != 0 || !w.flag(MAX) {
        return;
    }
    match s {
        Signal::Enter if w.flag(RELEASED) => {
            // The release that the current cast triggers cannot retroactively
            // change its own motion, cancel windows or attack speed.
            out.push(Command::Local(ON_ENTRY, 1.));
            if w.flag(DEADLINE) {
                out.push(Command::Set(DEADLINE, 0.));
            }
            if passive::aggressive(t.skill())
                && !w.flag(SPENT)
                && !(t.skill() == 297 && learned(w, 314) > 0)
                && !split::exempt_from_first_buffer(t)
            {
                out.push(Command::Set(SPENT, 1.));
                out.push(Command::Set(SPEND_START, w.now()));
            }
        }
        Signal::Enter if t.skill() == 315 => release(w, out),
        Signal::Frame(4) if (t.skill(), t.variant()) == (309, 1) && !w.flag(RELEASED) => {
            release(w, out);
        }
        _ => {}
    }
}

fn storm_body_bonus(speed: f64) -> f64 {
    // PRE58/59, MISS74 and PRE62C/65B: the median of the first
    // distinct kick, impact and return-to-idle rate ratios is 1.04383.
    // The ten ATK stops stay on the wall clock.
    0.0438 * speed / 100.
}

pub(super) fn storm_attack_clock(w: &World, rate: f64) -> f64 {
    if !w.flag(RELEASED) || rate <= 0. {
        return 1.;
    }
    // Storm Fist's ten 150 ms hits use object time. PRE62C: the
    // first-to-last interval shortens from ~950 ms to ~904 ms while
    // the body and finish follow the independent release clock.
    // Keep the existing stage clock and convert only the attack cues.
    let speed = passive::value(w.actor(), 285, 2);
    (1. + storm_body_bonus(speed)) / (1. + speed / (1000. * rate))
}

fn accel_bonus(speed: f64) -> f64 {
    0.025 * speed / 100.
}

pub(super) fn accel_echo_rate(w: &World, rate: f64) -> f64 {
    let bonus = if w.flag(MAX) && w.flag(RELEASED) {
        accel_bonus(passive::value(w.actor(), 285, 2))
    } else {
        0.
    };
    rate * (1. + bonus) + passive::spirit_delta(w)
}

pub(super) fn speed_bonus(w: &World, t: &Track) -> f64 {
    // B01 and MISS51 enter Pugnus Voluntatis already released. Their
    // transitions and recovery follow the same clock as C08 and C16
    // which only cross the threshold during the opening shockwaves.
    if t.value(ON_ENTRY) == 0. || t.skill() == 316 {
        return 0.;
    }
    let speed = passive::value(w.actor(), 285, 2);
    // BAG219 vs RED225B and RED231: the gaps within a volley and
    // the final 600 ms stay fixed. Across the three dashes (200 ms of
    // source motion) the nameplate crosses 8–17 ms earlier. Calibrate
    // only those transitions at the observed Lv1 release speed.
    if t.skill() == 307 {
        return if matches!(t.index, 0 | 2 | 4) {
            0.05 * speed / 100.
        } else {
            0.
        };
    }
    // The alternate timeline is already clocked at the trial's release speed.
    if t.value(super::super::AGGRESSIVE_ROUTE) != 0. {
        let skill = record(SkillKey::new(14, 5, 285));
        let observed = crate::profile::row(skill, skill.level, 2);
        return (speed - observed) / (1000. + observed);
    }
    // C53/MISS51 vs C43/MISS52: entering Accel Drive already
    // released shortens the body clock from ~2032 to ~1983 ms at
    // Lv1. Its newly registered shockwave has its own ACT clock.
    if t.skill() == 315 {
        return accel_bonus(speed);
    }
    if t.skill() == 308 && t.variant() != 2 {
        return storm_body_bonus(speed);
    }
    // PRE59/98/99: slam ~411..416, recovery ~855..859 ms. The slam's
    // 100 ms hit stop stays in wall time, including on a miss.
    if t.skill() == 309 && t.variant() == 1 {
        return 0.04 * speed / 100.;
    }
    // In K39/K41 a released Hurricane lasts 1700 ms instead of
    // 1804. The Lv1 +100 adds ten percentage points to the existing
    // ~170% animation rate. PRE58/59 confirm the same addition on
    // Heavenly Combination (798 ms to 750–754 ms on a miss).
    // RED237: adding the same +10 to 165% preserves the third punch
    // at ~607 ms. Multiplying 165% by 1.10 made it arrive at 584 ms.
    if matches!(t.skill(), 174 | 289 | 298 | 301..=304 | 308) && t.rate > 0. {
        return speed / (1000. * t.rate);
    }
    speed / 1000.
}

pub(crate) fn tick(w: &World, out: &mut Vec<Command>) {
    if !w.flag(MAX) {
        return;
    }
    if w.actor().hp == 0 {
        if w.flag(VALUE) {
            out.push(Command::Set(VALUE, 0.));
            out.push(Command::Set(WARNING_START, 0.));
        }
        if w.flag(RELEASED) {
            clear(w, out);
        }
        return;
    }
    if !w.flag(RELEASED) {
        let next = w.var(NEXT);
        if w.now() >= next && learned(w, 310) > 0 {
            let step = interval();
            let pulses = 1. + ((w.now() - next) / step).floor();
            out.push(Command::Set(NEXT, next + pulses * step));
            gain(w, combustion(w, 1) * pulses, out);
        }
        return;
    }
    if !w.flag(SPENT) || w.active().is_some() {
        return;
    }
    let deadline = w.var(DEADLINE);
    if deadline == 0. {
        out.push(Command::Set(DEADLINE, w.now() + w.var(BUFFER)));
    } else if w.now() >= deadline {
        clear(w, out);
        // The trial's pulse clock continues through release. Resume at
        // its next boundary without crediting any pulses spent at the cap.
        let period = interval();
        let next = ((w.now() / period).floor() + 1.) * period;
        out.extend([
            Command::Set(VALUE, combustion(w, 0)),
            Command::Set(NEXT, next),
        ]);
    }
}

fn clear(w: &World, out: &mut Vec<Command>) {
    out.extend([
        Command::RemoveBuff("superArmor"),
        Command::Set(RELEASED, 0.),
        Command::Set(END, w.now()),
        Command::Set(SPENT, 0.),
        Command::Set(SPEND_START, 0.),
        Command::Set(DEADLINE, 0.),
    ]);
}
