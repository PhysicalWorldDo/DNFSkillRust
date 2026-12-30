use super::*;

const DOUBLE_TAP_MS: f64 = 250.;

impl World {
    pub fn clear_taps(&mut self) {
        self.last_tap = None;
    }

    pub(super) fn update_gait(&mut self, sprint: bool) {
        let x = self.x_axis();
        let gait = if x != 0 && (sprint || self.actor.gait == Gait::Run) {
            Gait::Run
        } else if x != 0 || self.y_axis() != 0 {
            Gait::Walk
        } else {
            Gait::Idle
        };
        if gait != self.actor.gait {
            self.actor.gait = gait;
            self.actor.pose_since = self.now;
        }
    }

    pub fn input(&mut self, key: &str, down: bool) -> bool {
        self.button(key, down, true)
    }

    /// Only the same shortcut or a declared follow-up can signal the current cast.
    pub fn press_skill(&mut self, request: Request) -> bool {
        let previous = self.selection;
        let held = self.held("A");
        let busy = self.active.is_some();
        if !self.select(request) {
            return false;
        }
        let continuation = previous.key == request.key
            || self
                .active()
                .is_some_and(|t| t.stage.follow_shortcut == Some(request.key.id));
        let accepted = self.button("A", true, continuation);
        if !accepted {
            if busy {
                self.select(previous);
            }
            if !held {
                self.keys.remove("A");
            }
        }
        accepted
    }

    fn button(&mut self, key: &str, down: bool, can_repeat: bool) -> bool {
        self.emit(
            self.origin(),
            EventKind::Input {
                key: key.into(),
                down,
            },
        );
        let changed = if down {
            self.keys.insert(key.to_string())
        } else {
            self.keys.remove(key)
        };
        if matches!(key, "left" | "right" | "up" | "down") {
            if changed && self.active.is_none() && self.actor.hp > 0 {
                let x = self.x_axis();
                if x != 0 {
                    self.actor.pose.dir = x;
                }
                let mut sprint = false;
                if down && matches!(key, "left" | "right") {
                    let now = self.time();
                    sprint = self
                        .last_tap
                        .is_some_and(|(dir, at)| dir == x && now - at <= DOUBLE_TAP_MS);
                    self.last_tap = (x != 0).then_some((x, now));
                }
                self.update_gait(sprint);
            }
            return true;
        }
        if !down {
            if key == "X" {
                self.basic_due = None;
            }
            return true;
        }
        match key {
            "death" => {
                self.actor.hp = 0;
                self.interrupt("dead");
                return true;
            }
            "interrupt" | "cancel" => {
                return self.interrupt(if key == "cancel" {
                    "cancelled"
                } else {
                    "interrupted"
                });
            }
            "resetCD" => {
                if self.active.is_some() {
                    return self.refuse("busy");
                }
                self.cooldowns.clear();
                return true;
            }
            _ => {}
        }
        if can_repeat && let Some(mut cast) = self.active.take() {
            let mut consumed = false;
            if key == "A" && cast.track.stage.repeat {
                cast.extra += 1;
                consumed = true;
            }
            consumed |= self.signal(&mut cast.track, Signal::Button(key));
            self.active = Some(cast);
            if consumed {
                return true;
            }
        }
        if key == "X" {
            self.next_combo();
        }
        if let Some(action) = self.rules.input(self, key) {
            return self.perform(action);
        }
        match key {
            "A" => self.perform(InputAction::Cast(self.selection)),
            "shift" => self.incoming(500, true, self.held("down")),
            "damage" => self.incoming(100, true, false),
            _ => false,
        }
    }

    pub fn move_target(&mut self, id: &str, x: f64, y: f64, z: f64) -> bool {
        let Some(t) = self.targets.iter_mut().find(|t| t.id == id) else {
            return false;
        };
        if ![x, y, z].iter().all(|x| x.is_finite()) {
            return false;
        }
        t.pose.x = edge(x);
        t.pose.y = lane(y);
        t.pose.z = z.max(0.);
        t.previous = t.pose;
        true
    }

    fn next_combo(&mut self) {
        if self.active.is_none() {
            self.combo = if self.now - self.last_basic > 520. {
                0
            } else {
                self.combo + 1
            };
        }
    }
    pub(super) fn basic(&mut self) {
        self.next_combo();
        if let Some(action) = self.rules.input(self, "X") {
            self.perform(action);
        }
    }
    pub(super) fn perform(&mut self, action: InputAction) -> bool {
        match action {
            InputAction::Cast(r) => match self.rules.prepare(self, r) {
                Ok(plan) => self.cast(plan),
                Err(reason) => self.refuse(reason),
            },
            InputAction::Play(p) => self.cast(p),
            InputAction::Incoming(n) => self.incoming(n, true, self.held("down")),
            InputAction::Refuse(reason) => self.refuse(reason),
            InputAction::Interrupt(reason) => self.interrupt(reason),
            InputAction::Cancel => self.interrupt("cancelled"),
            InputAction::Ignore => true,
            InputAction::Apply(commands) => {
                self.apply_global(commands);
                true
            }
        }
    }
    pub(super) fn refuse(&mut self, reason: &'static str) -> bool {
        self.emit(self.origin(), EventKind::RejectCast { reason });
        false
    }
    pub fn incoming(&mut self, amount: i64, interrupt: bool, behind: bool) -> bool {
        if self.actor.hp == 0 || amount < 0 {
            return false;
        }
        let draw = self.rng.accuracy.next_unit();
        let mut ops = vec![];
        let mut net = self.rules.incoming(self, amount, behind, draw, &mut ops);
        self.apply_global(ops);
        let mut current = self.active.take();
        let mut armor = [
            "armor",
            "crusher",
            "iron",
            "superArmor",
            "rising",
            "guardArmor",
        ]
        .iter()
        .any(|key| self.has(key));
        if let Some(c) = &mut current {
            armor |= c.track.stage.armor;
            let guard = c.track.stage.guard;
            net = (net as f64 * (1. - c.track.stage.reduction)) as i64;
            if c.track.stage.invincible {
                net = 0;
            }
            if net > 0 && guard > 0. && !behind && !self.has("invincible") {
                if c.deferred_mp > 0 {
                    let mp = std::mem::take(&mut c.deferred_mp);
                    self.actor.mp = (self.actor.mp - mp).max(0);
                    self.emit(c.track.origin, EventKind::Payment { mp });
                }
                self.signal(&mut c.track, Signal::Block);
                net = (net as f64 * (1. - guard)) as i64;
            }
        }
        self.active = current;
        if self.has("invincible") {
            net = 0;
        }
        self.actor.hp = (self.actor.hp - net).max(0);
        self.emit(self.origin(), EventKind::Incoming { accepted: net });
        if self.actor.hp == 0 {
            self.interrupt("dead");
        } else if net > 0 && interrupt && !armor {
            self.interrupt("interrupted");
            let mut reaction = vec![];
            self.rules.after_hurt(self, &mut reaction);
            self.apply_global(reaction);
        }
        true
    }
}
