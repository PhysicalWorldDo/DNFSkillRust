use super::*;

const BODY_LOOP: &str = "newsummonghostkhazanbodyloop_00";
const BODY_END: &str = "newsummonghostkhazanbodyend_00";

/// 7142 Ghost Slash retains its attack coefficient. The physical stat used
/// by both settlement passes increases by the level row's STR value.
pub(crate) fn strength(w: &World, owner: dnf_sim::world::Origin) -> f32 {
    let Some(circle) = w
        .objects()
        .iter()
        .find(|o| o.track.object == Some(20011) && o.track.origin.cast == owner.cast)
    else {
        return 0.;
    };
    let skill = record(owner.request.key);
    let center = circle.track.pose;
    let actor = w.actor().pose;
    // Use the existing ghost-circle distance convention (Bremen). The
    // exact client boundary on the depth axis still needs a moving sample.
    if (actor.x - center.x).hypot(2. * (actor.y - center.y)) <= field(skill, 1) {
        row(skill, owner.request.level, 0) as f32
    } else {
        0.
    }
}

/// Both recasts retire the old 20011 immediately, but its figure still
/// dissolves as the new one appears. Only the outgoing image survives.
pub(super) fn replace(w: &World, t: &Track, out: &mut Vec<Command>) {
    out.push(Command::Recall(vec![t.skill()]));
    if let Some(previous) = w.effects().iter().find(|fx| {
        fx.track.request().key == t.request().key
            && fx.track.origin.cast != t.origin.cast
            && fx.track.stage.motion == BODY_LOOP
    }) {
        out.push(Command::EffectAt(
            previous.track.pose,
            Effect::new(BODY_END).behind(),
        ));
    }
}

/// Empty-room frames show the figure before the circle's "Create Saya Body"
/// marker. Draw it on the circle's clock, behind the actor and independently
/// of the three registered glows. The start ANI releases on its own last frame.
fn body(w: &World, t: &Track, fading: bool, out: &mut Vec<Command>) {
    let mut draw = if fading {
        if t.value("body_end") != 0. {
            return;
        }
        out.push(Command::Local("body_end", 1.));
        out.push(Command::ClearLayers(t.object));
        Effect::new(BODY_END)
    } else if t.elapsed == 0. && !t.motion.clock.looped {
        Effect::new("newsummonghostkhazanbodystart_00")
    } else {
        if t.value("body_loop") != 0.
            || w.effects().iter().any(|fx| {
                fx.track.origin.cast == t.origin.cast
                    && t.object
                        .is_some_and(|id| fx.track.value("group") == f64::from(id))
            })
        {
            return;
        }
        out.push(Command::Local("body_loop", 1.));
        let mut layer = Effect::new(BODY_LOOP);
        layer.hold_last = true;
        layer
    };
    draw.bound = true;
    draw.group = if fading { Some(t.skill()) } else { t.object };
    out.push(Command::Effect(draw.behind()));
}

/// The native circle keeps its identity through start, loop and fade.
pub(super) fn update(w: &World, t: &Track, out: &mut Vec<Command>) {
    let skill = record(t.request().key);
    let age = w.now() - t.start;
    let duration = field(skill, 3);
    let fade = field(skill, 4);
    if age >= duration + fade {
        out.push(Command::Next);
        return;
    }
    body(w, t, age >= duration, out);
    let clip = &t.motion.clock;
    if clip.looped {
        if t.elapsed >= clip.duration_ms {
            out.push(Command::LoopClip);
        }
    } else if age >= clip.duration_ms {
        // Registration precedes the first object update. Carry the time
        // since registration across the Start -> Loop boundary.
        out.push(Command::ObjectMotion(
            "newsummoncirclekhazanloop_00".into(),
            1.,
        ));
        out.push(Command::ClockAt(age - clip.duration_ms));
    }
    if age >= duration {
        let alpha = (255. * (duration + fade - age) / fade) as u8;
        out.push(Command::DrawAlpha(alpha));
        out.push(Command::LayerAlpha(t.skill(), alpha));
    }
}
