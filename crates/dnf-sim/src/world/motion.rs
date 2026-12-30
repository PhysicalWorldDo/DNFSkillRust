use super::*;
impl World {
    fn replaced_draw(&self, t: &mut Track, effects: &[Effect]) -> Option<usize> {
        let binding = t.stage.object_draw.as_ref()?;
        if t.frame < binding.frame {
            return None;
        }
        // Consume once, even if the binding has gone stale. A later seek or
        // a second visit to this frame is a different allocation.
        let binding = t.stage.object_draw.take()?;
        if t.object != Some(binding.object)
            || t.motion.clock.path != binding.parent
            || t.stage.motion != binding.parent
            || t.frame != binding.frame
        {
            return None;
        }
        let (when, Command::Effect(effect)) = t.stage.cues.get(binding.cue)? else {
            return None;
        };
        if *when != binding.when || effect != &binding.effect || t.triggered.contains(&binding.cue)
        {
            return None;
        }
        // Only a cue due in this same object update may stand in for the
        // template. Leave the original command, pose, time and release intact.
        if let When::Time(ms) = when
            && t.elapsed < *ms
        {
            return None;
        }
        let rule = ObjectDrawRule {
            object: binding.object,
            parent: &binding.parent,
            frame: binding.frame,
            slot: binding.slot,
            child: &effect.name,
            args: binding.args,
        };
        let index = self
            .library
            .object_draw_index(self.media_key(t.request().key), rule)?;
        let automatic = effects.get(index)?;
        (automatic.name == rule.child && automatic.offset == rule.args).then_some(index)
    }

    /// Keep elapsed time and already fired cues intact when the following
    /// animation frames change from the casting to the attack channel.
    pub(super) fn retime(&mut self, t: &mut Track, from: usize, rate: f64, elapsed_anchor: bool) {
        if rate == t.rate {
            return;
        }
        let Some(next) =
            self.library
                .motion(self.media_key(t.request().key), &t.motion.clock.path, rate)
        else {
            return;
        };
        if from >= next.clock.frames.len() {
            return;
        }
        let edge = &next.clock.frames[from];
        let offset = if elapsed_anchor && edge.end_ms > edge.start_ms {
            let count = (t.elapsed * t.rate / rate + 1e-7).trunc();
            t.elapsed - count.clamp(edge.start_ms, (edge.end_ms - 1.).max(edge.start_ms))
        } else {
            t.frame_start(from) - edge.start_ms
        };
        let boundary = edge.start_ms + offset;
        let old = t.motion.clock.duration_ms;
        for (frame, new) in t
            .motion
            .clock
            .frames
            .iter_mut()
            .zip(next.clock.frames)
            .skip(from)
        {
            frame.start_ms = new.start_ms + offset;
            frame.end_ms = new.end_ms + offset;
        }
        t.motion.clock.duration_ms = next.clock.duration_ms + offset;
        if t.limit == old {
            t.limit = t.motion.clock.duration_ms;
        }
        t.rate = rate;
        t.motion.cues.truncate(t.cue_index);
        t.motion
            .cues
            .extend(next.cues.into_iter().filter_map(|mut c| {
                c.time += offset;
                (c.time >= boundary).then_some(c)
            }));
    }
    pub(super) fn seek(&mut self, t: &mut Track, frame: usize) {
        if frame >= t.motion.clock.frames.len() {
            return;
        }
        t.elapsed = t.frame_start(frame);
        t.frame = frame as i32 - 1;
        t.cue_index = t.motion.cues.partition_point(|c| c.time < t.elapsed);
        self.visit(t);
    }
    /// Keep the fractional overrun on the animation clock. Object age,
    /// ownership and previously struck targets survive the new pass.
    pub(super) fn loop_clip(&mut self, t: &mut Track) {
        let duration = t.motion.clock.duration_ms;
        if t.motion.clock.looped && duration > 0. && t.elapsed >= duration {
            t.elapsed %= duration;
            t.frame = -1;
            t.cue_index = 0;
            self.visit(t);
        }
    }
    /// ANI loop ends are inclusive. The start time comes from the scaled
    /// clock so the opening frames run once, even after an attack-speed change.
    pub(super) fn repeat_motion(&mut self, t: &mut Track) {
        let mut markers = t.motion.markers.iter();
        let Some(start) = markers.find(|m| m.tag == "loop start") else {
            return;
        };
        let Some(end) = markers.find(|m| m.tag == "loop end") else {
            return;
        };
        let Some(&count) = end.values.first() else {
            return;
        };
        let frames = &t.motion.clock.frames;
        let (Some(first), Some(last)) = (
            frames.get(start.frame as usize),
            frames.get(end.frame as usize),
        ) else {
            return;
        };
        let draw = t.origin.entity != 0 && t.object.is_none();
        let repeats = t.value("aniRepeats");
        let head = first.start_ms;
        let span = last.end_ms - head;
        if span <= 0.
            || t.elapsed < last.end_ms
            || !count.is_finite()
            || count.fract() != 0.
            || repeats >= count
            || (draw && end.frame as usize + 1 != frames.len())
        {
            return;
        }
        // Draws run until their final pass or owner release. A held cast has
        // already extended its deadline and must keep the same time to release.
        let excess = t.elapsed - last.end_ms;
        if draw {
            t.elapsed = head + excess % span;
        } else {
            t.elapsed = head + excess;
            t.limit -= span;
        }
        t.frame = start.frame - 1;
        t.cue_index = t.motion.cues.partition_point(|c| c.time < head);
        t.vars.insert("aniRepeats", repeats + 1.);
        self.visit(t);
    }
    pub(super) fn visit(&mut self, t: &mut Track) {
        let draw = t.origin.entity != 0 && t.object.is_none();
        while let Some(cue) = t.motion.cues.get(t.cue_index)
            && cue.time <= t.elapsed
        {
            self.voice(t.origin, &cue.key, t.pose, false, 0);
            t.cue_index += 1;
        }
        while t
            .motion
            .clock
            .frames
            .get((t.frame + 1) as usize)
            .is_some_and(|f| f.start_ms <= t.elapsed)
        {
            t.frame += 1;
            if !draw {
                self.emit(t.origin, EventKind::Frame { frame: t.frame });
            }
            for marker in t.motion.markers.iter().filter(|m| m.frame == t.frame) {
                match marker.tag.as_str() {
                    "flash" => self.add_flash(marker, t.rate),
                    "shake" if marker.values.len() >= 2 => {
                        let (duration, power) = (marker.values[0], marker.values[1]);
                        self.add_shake(duration, power);
                        if !draw {
                            self.emit(t.origin, EventKind::Shake { duration, power });
                        }
                    }
                    _ => {}
                }
            }
            if draw {
                if t.nesting < 6 {
                    for mut effect in self.library.draws(&t.motion.clock.path, t.frame) {
                        effect.scale *= t.scale;
                        self.draw_child(t.origin, t.pose, t.rate, effect, t.nesting + 1);
                    }
                }
                // A handed-off actor retains its own frame commands,
                // including any pending marker-bound attack objects.
                if t.detached_speed.is_some() {
                    self.signal(t, Signal::Frame(t.frame));
                }
                continue;
            }
            let mut effects = self.library.draws(&t.motion.clock.path, t.frame);
            if t.stage.object_draw.is_some()
                && let Some(index) = self.replaced_draw(t, &effects)
            {
                effects.remove(index);
            }
            for mut effect in effects {
                effect.scale *= t.scale;
                self.draw(t.origin, t.pose, t.rate, effect);
            }
            self.signal(t, Signal::Frame(t.frame));
        }
    }
    pub(super) fn advance_track(&mut self, t: &mut Track) -> bool {
        let delta = if t.stage.previous_interval && t.previous_step > 0. {
            t.previous_step
        } else {
            self.dt
        };
        t.previous_step = self.dt;
        if t.freeze > 0. {
            t.freeze = actor::pause_left(t.freeze, delta);
            return false;
        }
        t.previous = t.pose;
        t.elapsed += delta * t.detached_speed.unwrap_or(1.);
        if (t.elapsed - t.elapsed.round()).abs() < 1e-8 {
            t.elapsed = t.elapsed.round();
        }
        if t.origin.entity == 0 {
            t.active_ms += self.dt;
            let u = t.fraction();
            let dx = match t.stage.travel {
                Travel::Stay | Travel::Fall(_) => None,
                Travel::Ease(d) => Some(d * (1. - (1. - u).powi(2))),
                Travel::Linear(d) => Some(d * u),
                Travel::Slide { speed, duration } => {
                    let time = t.elapsed.min(t.limit).min(duration) * 0.001;
                    Some(
                        (speed * (1. - 0.5 * time * 1000. / duration) * time * t.rate + 0.5)
                            .floor(),
                    )
                }
                Travel::ToFrame { dx, frame } => {
                    Some((dx * (t.elapsed / t.frame_start(frame).max(1.)).min(1.) + 0.5).floor())
                }
                Travel::Speed { speed, start, stop } => {
                    Some(speed * (t.elapsed.min(stop) - start).max(0.) / 1000.)
                }
            };
            let p = &mut self.actor.pose;
            if let Some(d) = dx {
                p.x = edge(t.from.x + p.dir as f64 * d);
            }
            if t.stage.dy != 0. {
                p.y = lane(t.from.y + t.stage.dy * u);
            }
            if let Travel::Fall(height) = t.stage.travel {
                p.z = (height - 700. * (t.elapsed / 1000.).powi(2)).max(0.);
            }
            if let Some((arc, z)) = t.stage.arc {
                p.z = (t.from.z * (1. - u) + z * u + 4. * arc * u * (1. - u)).max(0.);
            }
            t.pose = *p;
            self.signal(t, Signal::Travel);
        }
        self.visit(t);
        if t.origin.entity != 0 && t.object.is_none() && t.elapsed >= t.motion.clock.duration_ms {
            self.repeat_motion(t);
        }
        true
    }
}
