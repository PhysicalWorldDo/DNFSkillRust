use super::*;
use crate::common::group::multi;

fn attack_stage(w: &World, r: Request, slot: u32) -> Stage {
    let stage = Stage::new(slot);
    if r.variant != 0 || w.actor().weapon != "light" {
        return stage.whole();
    }
    // The dash and draw both make their first contact on the next update.
    // Then use collision substeps for the 30/60 ms hit stops. The uppercut
    // continues the dash clock without another full update at the boundary.
    if slot == 45 {
        stage
    } else {
        let interval = stage.contact_interval;
        stage.whole().at(0., Command::Interval(interval))
    }
}

pub(super) fn crash(w: &World, r: Request) -> Vec<Stage> {
    // The demo only supplies the optional downswing input. Both opening
    // stages use the manual collision clock, including light-sword hit stops.
    let timing = Request { variant: 0, ..r };
    let mut dash = attack_stage(w, timing, 44)
        .manual_media()
        .armor()
        .strike(Strike::new(41, 1).pause(30.))
        .enter(voice("CCRASH_CRASH"))
        .enter(voice("SM_CHARGE_CRASH"))
        .enter(voice("CCRASH_MOVING"))
        .enter(Effect::new("character/swordman/effect/animation/chargecrash/dash.ani").attach())
        .enter(Effect::new("dustdash").depth(2).attach());
    for f in 1..multi(w, r, "attack1").0 {
        dash = dash.frame(f as i32, Command::Clear);
    }
    let mut upper = attack_stage(w, timing, 45)
        .manual_media()
        .armor()
        .strike(Strike::new(42, 2).pulses(multi(w, r, "attack2").0, 52.))
        .enter(voice("SM_CHARGE_CRASH_UP"))
        .frame(1, Effect::new("up-slash").attach());
    if learned(w, 239) > 0 {
        let blade = Spawn::new(25536, "attack_sol")
            .path("state_of_limit_crash_05")
            .x(50.)
            .scale(1.1);
        // The blade's 600 ms lifetime starts at registration.
        let blade = if upper.contact_interval > 0. {
            blade.draw_first()
        } else {
            blade
        };
        upper = upper.enter(blade);
    }
    let mut stages = vec![dash, upper];
    if matches!(w.actor().weapon.as_str(), "heavy" | "blunt") && mastery(w) >= 7 {
        stages.push(
            Stage::new(46)
                .manual_media()
                .hit(43, 3)
                .enter(voice("SM_CHARGE_CRASH_DOWN"))
                .enter(Effect::new("down-slash").attach()),
        );
    }
    stages
}
pub(super) fn wave(w: &World, r: Request) -> Vec<Stage> {
    // Both light-sword VP routes reach the attack's first collision on the
    // update following the transition. Whole ticks also round up hit stop.
    let light_vp = w.actor().weapon == "light" && r.variant != 0;
    let (ready, strike) = if light_vp {
        (Stage::new(98), Stage::new(99))
    } else {
        (Stage::new(98).whole(), attack_stage(w, r, 99))
    };
    let ready = ready
        .manual_media()
        .rate(if r.variant == 1 { 1.67 } else { 1. })
        .hold_at(90., row(record(r.key), r.level, 2))
        .enter(Effect::new("chargestartfront_00").attach());
    let mut strike = strike
        .manual_media()
        .hit(65, 1)
        .enter(Command::Swung)
        .enter(Effect::new("attackfront_00").depth(2).rate(1.))
        .enter(Effect::new("attackbottom_00").depth(-3).rate(1.));
    if let Some(sound) = w.weapon_cue(r.key, 1) {
        strike = strike.frame(1, voice(sound));
    }
    vec![ready, strike]
}

fn wave_duration(r: Request) -> f64 {
    let skill = record(r.key);
    // 115us 0x143022158..0x1430221e3 adds static[6] to level[3].
    // Flowing Blade adds 5100 to that field in the VP2 option.
    let bonus = if r.variant == 2 { 5100. } else { 0. };
    row(skill, r.level, 3) + field(skill, 6) + bonus
}

pub(super) fn burst(w: &World, r: Request) -> Vec<Stage> {
    let m = record(r.key);
    let light = w.actor().weapon == "light";
    if r.variant == 1 {
        let body = Stage::new(381)
            .manual_media()
            .armor()
            .enter(Effect::new("chagecrashexvpbodyfront_13").attach())
            .enter(Effect::new("chagecrashexvpbodyback_09").behind().attach());
        let front = Effect::new("chagecrashexvpfronteffect_00").depth(2);
        let back = Effect::new("chagecrashexvpbackeffect_00").depth(-2);
        let bottom = Effect::new("chagecrashexvpbottom_00").depth(-3);
        if !light {
            return vec![
                body.hit(215, 3)
                    .scale(1.35)
                    .frame(12, front)
                    .frame(12, back)
                    .frame(12, bottom),
            ];
        }
        // Both tables select attack3. The knockback accepts a contact, but
        // only the replacement table writes HP. Both use unscaled ANI boxes.
        let mut knockback = Strike::new(214, 3);
        knockback.contact_only = true;
        let speed = (1000. + (rate(w, r.key) - 1.) * 400.).trunc() / 1000.;
        return vec![
            body.rate(speed)
                .strike(knockback)
                .frame(6, bottom)
                .frame(11, Command::Install(Strike::new(215, 3)))
                .frame(12, back)
                .frame(13, front),
        ];
    }
    let mut stages = vec![
        Stage::new(359)
            .manual_media()
            .rate(1.)
            .enter(voice("CHARGE_BURST_READY")),
    ];
    for i in 1..=3 {
        let mut a = Stage::new(359 + i)
            .manual_media()
            .rate(1.)
            .hit(65 + i, i)
            .armor();
        a.turn = i > 1;
        if i == 3 {
            let at = if light { When::Frame(4) } else { When::Enter };
            a = a
                .on(at, Effect::new("attack3front_00"))
                .on(at, Effect::new("attack3back_00").behind());
        } else {
            if !light {
                a = a.dx(field(m, 0));
            }
            a = a.enter(voice("CHARGE_BURST_SLASH"));
            for (layer, depth) in [("fronta", 1), ("frontb", 2), ("backa", -1)] {
                a = a.enter(
                    Effect::new(format!("attack{i}{layer}_00"))
                        .depth(depth)
                        .attach(),
                );
            }
        }
        stages.push(a);
    }
    // Preserve the first collision update in a recorded clock. Splitting
    // a 12 ms step gives the shoulder a spurious hit behind the caster.
    if light && w.custom_steps() {
        for stage in &mut stages {
            stage.contact_interval = 0.;
        }
    }
    stages
}

pub(super) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    let r = t.request();
    let v = |i| row(record(r.key), r.level, i);
    match (t.skill(), t.object, t.index, s) {
        (68, None, 0, Signal::Travel) => {
            // The last dash update translates for the entire elapsed interval.
            let m = record(r.key);
            let (speed, accel) = (field(m, 0), field(m, 1));
            let sec = (t.elapsed * 0.001).min(-speed / accel);
            let dx = ((speed + 0.5 * accel * sec) * sec * t.rate).round();
            out.push(Command::Position([
                t.from.x + t.pose.dir as f64 * dx,
                t.pose.y,
                t.pose.z,
            ]));
        }
        (68, None, 0 | 1, Signal::Button("A")) => out.push(Command::Local("extra", 1.)),
        (68, None, 1, Signal::Exit)
            if t.variant() == 0 && !w.held("A") && t.value("extra") == 0. =>
        {
            out.push(Command::StopAfter)
        }
        (68, None, 2, Signal::Frame(3)) if w.actor().weapon == "blunt" => {
            let mut o = Spawn::new(20059, "shock_blunt").x(94.);
            for &i in &t.targets {
                o = o.on(When::Enter, Command::Remember(i));
            }
            out.push(o.into());
        }
        (97, None, 0, Signal::Clock) if t.value("chargeLoop") == 0. => {
            // FocusA frames 0..3 belong to the intro. The next clip starts
            // at frame 4, even if holding A has stopped the actor's clock.
            if !w.effects().iter().any(|fx| {
                fx.track.origin.cast == t.origin.cast
                    && fx.track.stage.motion == "chargestartfront_00"
            }) {
                out.push(Command::Local("chargeLoop", 1.));
                out.push(Effect::new("chargeloopfront_00").attach().into());
            }
        }
        (97, None, 1, Signal::Frame(2)) => {
            let mut wave = Spawn::new(20064, 2).path("swordforce_00").at(0., 0., 50.);
            // On the substepped attack, frame zero starts one collision
            // update after creation. Keep the existing whole-step clock for
            // the other routes and recordings with explicit update intervals.
            if t.stage.contact_interval == 0. || w.custom_steps() {
                wave = wave.next_update();
                wave.stage.previous_interval = true;
            }
            wave.stage.substep_while_idle = t.variant() != 0 && w.actor().weapon == "light";
            for &i in &t.targets {
                wave = wave.on(When::Enter, Command::Remember(i));
            }
            out.push(Command::Local("wave", 1.));
            out.push(wave.into());
        }
        (97, Some(20064), _, Signal::Clock) => {
            if t.value("max") == 0. {
                let ms = t.active_ms.trunc();
                if ms >= wave_duration(r) {
                    out.push(Command::Local("max", 1.));
                }
                out.push(Command::Scale((1. + ms * 0.001875) as f32 as f64));
            }
        }
        (97, Some(20064), _, Signal::Update) => {
            // State 2 loops in place. State 3 stops growth and lets the
            // current ANI pass finish before removing the object.
            if t.value("max") == 0. && t.elapsed >= t.motion.clock.duration_ms {
                out.push(Command::LoopClip);
            }
            // 0x143021b14 interpolates 255 -> 0 over the second half. Alpha
            // uses the current tick, while scale uses the previous interval.
            let half = (wave_duration(r) * 0.5).trunc() as f32;
            let fade = t.active_ms.trunc() as f32 - half;
            let alpha = if fade >= half {
                0
            } else if fade <= 0. {
                255
            } else {
                (255. - 255. * fade / half) as u8
            };
            if alpha != t.draw_alpha {
                out.push(Command::DrawAlpha(alpha));
            }
        }
        (97, _, _, Signal::Contact(i)) if w.actor().weapon == "light" => {
            let life = v(9);
            let mut shock = vec![Command::Status(i, "shock", life)];
            // The blade computes attack3. Its 30582 receiver writes once
            // on the next update, then every 500 ms, without new contacts.
            if t.object.is_none() && !w.targets()[i].control_immune {
                shock.push(Command::Periodic {
                    target: i,
                    key: "attack3",
                    interval: 500.,
                    delay: Some(0.),
                    duration: life - 500.,
                });
            }
            out.push(Command::Chance(v(7) / 1000., shock));
        }
        (98, None, 0, Signal::Clock)
            if t.strike().is_some_and(|s| s.contact_only)
                && !t.targets.is_empty()
                && t.value("knockbackStop") == 0. =>
        {
            // Slot 214 stops the caster once without a damage flash or hit cue.
            out.push(Command::Local("knockbackStop", 1.));
            if let Some(ms) = t.table.as_ref().and_then(|table| table.pause) {
                out.push(Command::Pause(ms));
            }
        }
        (98, None, 1 | 2, Signal::Travel) if w.actor().weapon == "light" => {
            // Both dashes stop at the start of the final pose (200/195 ms).
            // Round the world coordinate after mirroring, including on return.
            let m = record(r.key);
            let distance = field(m, 0) * (1. + field(m, 4) / 100.);
            let stop = t.frame_start(t.motion.clock.frames.len() - 1);
            let u = (t.elapsed / stop).min(1.);
            let x = t.from.x + t.pose.dir as f64 * distance * u * (2. - u);
            out.push(Command::Position([x.floor(), t.pose.y, t.pose.z]));
        }
        (98, None, 1 | 2, Signal::Contact(i)) => {
            let target = &w.targets()[i];
            if !target.fixed
                && !target.control_immune
                && (t.variant() == 2 || !matches!(target.mode.as_str(), "armor" | "ungrabbable"))
            {
                out.push(Command::PullTarget(
                    i,
                    [t.pose.x + 72. * t.pose.dir as f64, t.pose.y, target.pose.z],
                ));
            }
            if t.index == 1 {
                out.push(Command::Status(i, "stun", v(5)));
            }
        }
        _ => {}
    }
}
