use super::*;

// The direction is sampled at cast time, even when released before the
// finisher. Adjust each image's path and its corresponding blast together.
pub(in crate::live) fn extend(plan: &mut Plan) {
    let variant = plan.request.variant;
    for (index, stage) in plan.stages.iter_mut().enumerate() {
        for (_, op) in &mut stage.cues {
            let op = if let Command::Timeline(tail) = op {
                let Some((_, delayed)) = tail.cues.first_mut() else {
                    continue;
                };
                delayed
            } else {
                op
            };
            match op {
                Command::Spawn(o) if o.id == 25651 => {
                    if variant == 1 {
                        for (_, point) in &mut o.waypoints {
                            point[0] *= 1.5;
                        }
                    } else {
                        o.stage
                            .cues
                            .push((When::Enter, Command::Local("rushForward", 1.)));
                    }
                }
                Command::Spawn(o) if variant == 1 && matches!(o.id, 25652 | 25653) => {
                    o.offset[0] += if index == 5 { 100. } else { 82. };
                }
                Command::Effect(fx)
                    if variant == 1 && fx.name.ends_with("saintillusionex03front_06.ani") =>
                {
                    fx.offset[0] += 100.
                }
                _ => {}
            }
        }
    }
}

pub(in crate::live) fn actor(w: &World, t: &Track, signal: Signal<'_>, out: &mut Vec<Command>) {
    if signal == Signal::Button("jump") && t.variant() != 2 && matches!(t.index, 2 | 3) {
        // VP1 schedules the third explosion in its next actor phase. Only
        // keep it if the third moving image actually left the caster.
        if t.variant() == 1 && t.value("thirdLaunched") == 0. {
            out.push(Command::Local("skipThird", 1.));
        }
        out.push(Command::Goto(4));
    }
    if t.variant() == 1 {
        if t.index == 3
            && out
                .iter()
                .any(|op| matches!(op, Command::Spawn(o) if o.id == 25651))
        {
            out.push(Command::Local("thirdLaunched", 1.));
        }
        if t.index == 4 && t.value("skipThird") != 0. {
            out.retain(|op| !matches!(op, Command::Spawn(o) if matches!(o.id, 25652 | 25653)));
        }
        return;
    }
    let last = if t.variant() == 2 { 1 } else { 5 };
    if t.index < last {
        return;
    }
    match signal {
        Signal::Enter if t.index == last => out.extend([
            Command::Local("rushStart", w.now() + 4.),
            Command::Local("rushX", t.pose.x),
        ]),
        Signal::Travel => {
            let fraction = ((w.now() - t.value("rushStart")) / 133.).clamp(0., 1.);
            let mut dx = (200. * (1. - (1. - fraction).powi(2))).round();
            if w.var("rushStopped") == t.origin.cast as f64 {
                dx = dx.min(w.var("rushReach"));
            }
            out.push(Command::Position([
                t.value("rushX") + dx * f64::from(t.pose.dir),
                t.pose.y,
                t.pose.z,
            ]));
        }
        _ => {}
    }
}

// One moving image owns its blast and healing layer. It either touches
// something along the path or reaches the end of its dash, never both.
pub(in crate::live) fn detonate(
    w: &World,
    t: &Track,
    signal: Signal<'_>,
    cast: &Cast,
    out: &mut Vec<Command>,
) {
    let phase = t.value("livePhase") as usize;
    let p = &cast.stages[phase];
    let last = if t.variant() == 2 {
        phase == 1
    } else {
        phase == 5
    };
    let contact = matches!(signal, Signal::Contact(_));
    if t.value("exploded") > 0.
        || !(contact || signal == Signal::Update && t.elapsed >= if last { 133. } else { 174. })
    {
        return;
    }
    out.extend([Command::Local("exploded", 1.), Command::Close]);
    if contact {
        out.push(Command::Finish);
    }
    let mut shift = 0.;
    if last {
        // The last image starts three pixels behind its owner. Its front
        // layer, blast and healing pulse share the same final center.
        let progress = ((t.pose.x - t.from.x) * f64::from(t.pose.dir)).max(0.);
        let reach = if contact {
            let min = match (t.variant(), t.value("rushForward") > 0.) {
                (2, true) => 49.,
                (2, false) => 32.,
                (_, true) => 34.,
                _ => 29.,
            };
            let reach = progress.max(min);
            out.extend([
                Command::Set("rushStopped", t.origin.cast as f64),
                Command::Set("rushReach", reach),
            ]);
            reach
        } else {
            200.
        };
        shift = reach - progress + 3.;
        for layer in p.fx.iter().filter(|l| l.on_hit) {
            if let Command::Effect(mut fx) = layer.draw(None) {
                fx.offset[0] += shift;
                out.push(fx.into());
            }
        }
    }
    for (i, o) in p.objects.iter().enumerate().filter(|(_, o)| o.layer.on_hit) {
        let mut body = o.spawn(w, phase, i, None, false);
        body.offset[0] += shift;
        out.push(body.into());
    }
}
