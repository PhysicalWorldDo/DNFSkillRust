use super::*;
impl World {
    pub(super) fn add_buff(&mut self, origin: Origin, key: &'static str, duration: f64) {
        let until = if duration < 0. {
            f64::INFINITY
        } else {
            self.now + duration
        };
        let old = self.buffs.insert(
            key,
            Buff {
                origin,
                start: self.now,
                until,
            },
        );
        self.emit(
            origin,
            if old.is_some() {
                EventKind::RefreshBuff { key, duration }
            } else {
                EventKind::Buff { key, duration }
            },
        );
    }
    pub(super) fn remove_buff(&mut self, key: &'static str) {
        if let Some(b) = self.buffs.remove(key) {
            self.emit(b.origin, EventKind::Expire { key });
        }
    }
    pub(super) fn add_status(
        &mut self,
        origin: Origin,
        i: usize,
        name: &'static str,
        duration: f64,
    ) {
        let Some(t) = self.targets.get_mut(i) else {
            return;
        };
        if t.hp <= 0 || t.mode == "immune" || t.control_immune {
            return;
        }
        let prior = t.statuses.insert(name, self.now + duration).is_some();
        if matches!(name, "grab" | "overpower") && t.grabbable() {
            t.state = "held";
            t.velocity = [0.; 3];
        }
        if prior {
            return;
        }
        let target = t.id.clone();
        self.emit(
            origin,
            EventKind::Status {
                target,
                name,
                duration,
            },
        );
    }
    pub(super) fn periodic(
        &mut self,
        origin: Origin,
        target: usize,
        key: &'static str,
        interval: f64,
        delay: Option<f64>,
        duration: f64,
    ) {
        if interval <= 0. || duration <= 0. {
            return;
        }
        let next = delay.map_or_else(
            || ((self.now / interval).floor() + 1.) * interval,
            |ms| self.now + ms,
        );
        let until = self.now + duration;
        if let Some(p) = self
            .periodic
            .iter_mut()
            .find(|p| p.target == target && p.key == key && p.origin.cast == origin.cast)
        {
            p.until = p.until.max(until);
            return;
        }
        self.periodic.push(Periodic {
            shocks: vec![],
            origin,
            target,
            key,
            interval,
            next,
            until,
        });
    }
    pub(super) fn shock(&mut self, o: Origin, target: usize, life: f64, key: &'static str) {
        if life <= 0.
            || self
                .targets
                .get(target)
                .is_none_or(|t| t.control_immune || t.hp <= 0 || t.mode == "immune")
        {
            return;
        }
        let prior = self.targets[target]
            .statuses
            .get("shock")
            .copied()
            .unwrap_or(0.)
            - self.now;
        self.add_status(o, target, "shock", life.max(prior));
        let stack = ShockStack {
            at: self.now,
            until: self.now + life,
            charges: (life / 1000.).floor().max(1.) as u32,
        };
        if let Some(group) = self
            .periodic
            .iter_mut()
            .find(|p| p.target == target && p.key == key && !p.shocks.is_empty())
        {
            group.until = group.until.max(stack.until);
            group.shocks.push(stack);
        } else {
            self.periodic.push(Periodic {
                origin: o,
                target,
                key,
                next: ((self.now / 500.).floor() + 1.) * 500.,
                interval: 500.,
                until: stack.until,
                shocks: vec![stack],
            });
        }
    }
    pub(super) fn update_status(&mut self) {
        for i in 0..self.targets.len() {
            if self.targets[i].marks.is_empty() {
                continue;
            }
            let t = &mut self.targets[i];
            let mut due = vec![];
            t.marks.retain(|_, &mut (_, until, origin, key)| {
                if t.hp <= 0 {
                    return false;
                }
                if self.now < until {
                    return true;
                }
                if !t.control_immune {
                    due.push((origin, key));
                }
                false
            });
            for (o, key) in due {
                self.write(o, i, key, false);
            }
        }
        if !self.periodic.is_empty() {
            for mut p in std::mem::take(&mut self.periodic) {
                if !self.targets.get(p.target).is_some_and(|t| t.hp > 0) {
                    continue;
                }
                let electric = !p.shocks.is_empty();
                while self.now >= p.next && p.next <= p.until {
                    let mut pay = p.shocks.is_empty();
                    let (due, strikes) = self.targets[p.target].strikes;
                    if due == p.next {
                        for s in &mut p.shocks {
                            if s.at < due && due <= s.until && s.charges > 0 && strikes > 0 {
                                pay = true;
                                s.charges = s.charges.saturating_sub(strikes);
                            }
                        }
                    }
                    if pay {
                        self.write(p.origin, p.target, p.key, true);
                    }
                    p.next += p.interval;
                }
                // Spent charges no longer own a payment slot. A later application
                // creates a new group in the order in which it was received.
                if electric {
                    p.shocks.retain(|s| s.charges > 0 && s.until >= p.next);
                    if p.shocks.is_empty() {
                        continue;
                    }
                }
                if self.now < p.until {
                    self.periodic.push(p);
                }
            }
        }
        let expired = self
            .buffs
            .iter()
            .filter_map(|(k, b)| (b.until <= self.now || self.actor.hp <= 0).then_some(*k))
            .collect::<Vec<_>>();
        for key in expired {
            self.remove_buff(key);
        }
    }
}
