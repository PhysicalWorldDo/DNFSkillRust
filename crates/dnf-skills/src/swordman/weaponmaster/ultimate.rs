use super::*;
use dnf_sim::control::{VolumeOrigin, bounds, overlaps};

pub(super) fn invisible() -> Stage {
    Stage::new(278)
        .armor()
        .manual_media()
        .strike(Strike::new(181, 1).pause(100.))
        .enter(Effect::new("startfront_18").at(0., 1., 0.))
        .at(0., Command::Trigger("invisibleStart"))
}
pub(super) fn exterminate(r: Request) -> Stage {
    Stage::new(319)
        .rate(1.)
        .invincible()
        .manual_media()
        .enter(voice("SM_CERTAIN_EXTERMINATION_01_1"))
        .enter(if r.variant == 0 {
            Command::Cooldown(86, 135000.)
        } else {
            Command::Cooldown(245, 170000.)
        })
        .frame(0, Command::Move([100., 0., 0.]))
        // The NEW layers share the body's timeline, including the blank
        // 620 ms before Bottom and Cover appear. The legacy F4/F11 draws
        // must not restart those clocks. End is a separate short clip.
        .frame(
            0,
            Effect::new("newcertainexterminationbackground_00")
                .depth(-5)
                .at(0., -1., 0.),
        )
        .frame(0, Effect::new("newcertainexterminationbottom_00").depth(-4))
        .frame(0, Effect::new("newcertainexterminationcover_00").depth(4))
        // F86 is the final strike. The 300 ms white fade in End_04
        // covers the return to the room, not the strike itself.
        .on(
            When::Exit,
            Effect::new("newcertainexterminationend_00").depth(5),
        )
}
pub(super) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    let r = t.request();
    let d = |i| field(record(r.key), i);
    match (t.skill(), t.object, s) {
        (113, None, Signal::Trigger("invisibleStart")) => {
            // Only the two frame-zero ANI draws repeat at the first update.
            out.extend(
                w.library()
                    .draws(&t.motion.clock.path, 0)
                    .into_iter()
                    .map(Command::Effect),
            );
        }
        (113, Some(109054733 | 109054734), Signal::Clock) if t.freeze > 0. && t.freeze < w.dt() => {
            // The scene clock keeps counting pulses while the ANI is paused.
            // Resume it inside the last step so each 20 ms impact cannot
            // consume two full 19.5 ms updates after the caster returns idle.
            out.extend([Command::ClockAt(t.elapsed - t.freeze), Command::Pause(0.)]);
        }
        (113, None, Signal::Contact(i)) if t.value("mark") == 0. => {
            out.push(Command::Local("mark", (i + 1) as f64))
        }
        (113, None, Signal::Frame(f)) if t.marker(f, "CreateInvisibleSword").is_some() => {
            out.push(
                Spawn::new(109054733, 2)
                    .path("slasheffecta_67")
                    .at(0., 1., 0.)
                    .pulses(d(0) as u32, d(1))
                    .frame_boxes()
                    .scene_clock()
                    .map_hit(|s| s.pause(20.))
                    .on(When::Enter, Command::PulseStart(80.))
                    .on(When::Enter, Command::Local("mark", t.value("mark")))
                    .into(),
            );
        }
        (113, Some(109054733), Signal::Update) if t.value("mark") > 0. => {
            let target = &w.targets()[t.value("mark") as usize - 1];
            if target.hp <= 0 || target.mode == "immune" {
                return;
            }
            let p = target.pose;
            let hurt = bounds(target.hurt(), VolumeOrigin::new(p.x, p.y, p.z, 1));
            let b = t.pose;
            let inside = t
                .motion
                .clock
                .frames
                .iter()
                .find(|f| !f.attack_boxes.is_empty())
                .is_some_and(|f| {
                    f.attack_boxes.iter().any(|v| {
                        overlaps(
                            bounds(v.map(f64::from), VolumeOrigin::new(b.x, b.y, b.z, b.dir)),
                            hurt,
                        )
                    })
                });
            if t.value("chase") > 0. || !inside {
                out.push(Command::Position([p.x, p.y + 1., b.z]));
                if t.value("chase") == 0. {
                    out.push(Command::Local("chase", 1.));
                    out.push(Effect::new("trackingslash_00").rate(1.).into());
                }
            }
        }
        (113, Some(109054733), Signal::Frame(f)) if t.marker(f, "CreateFinish").is_some() => {
            out.push(
                Spawn::new(109054734, 3)
                    .path("slasheffectb_00")
                    .draw_first()
                    .from(t.pose)
                    .at(0., 1., 0.)
                    .map_hit(|s| s.pause(100.))
                    .into(),
            );
        }
        (114, None, Signal::Frame(f)) => {
            for (tag, n) in [("Voice2", 5), ("Voice3", 6)] {
                if t.marker(f, tag).is_some() {
                    out.push(voice(&format!("SM_CERTAIN_EXTERMINATION_{n:02}_1")));
                }
            }
            if let Some(&index) = t.marker(f, "Attack").and_then(|a| a.first()) {
                let i = index as usize;
                if i < 3 {
                    out.push(voice(&format!("R_SM_CERTAIN_EXTERMINATION_{:02}", i + 2)));
                }
                let path = w.library().object_attack(109062055, i).unwrap_or("");
                out.push(
                    Spawn::new(109062055, "")
                        .motion(i)
                        .strike(Strike::new(path, i + 1))
                        .on(When::Enter, Command::Local("first", w.now() + w.dt()))
                        .on(When::Enter, Command::Local("index", index))
                        .into(),
                );
            }
        }
        (114, None, Signal::Exit | Signal::Interrupt) => {
            out.push(Command::Position([t.from.x, t.pose.y, t.pose.z]))
        }
        (114, Some(109062055), Signal::Clock) if t.frame >= 0 => {
            let j = match t.value("index") as usize {
                2 => 1,
                3 => 3,
                _ => return,
            };
            let n = t.value("pulses") + 1.;
            if n < d(j) && w.now() - t.value("first") >= n * d(j + 1) {
                out.extend([Command::Local("pulses", n), Command::Recheck]);
            }
        }
        _ => {}
    }
}
