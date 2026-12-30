//! 7142 mobile dolls. Each victim owns its ANI and hurt boxes, including
//! cases where the damage and down poses share an image but not a hull.
use super::{Target, edge, training::Training};
use crate::{Pose, media::AttackTable};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Body {
    Goblin,
    Balrog,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Doll {
    body: Body,
    age: f64,
    rebounded: bool,
    held_back: bool,
    inward: Option<Inward>,
}

impl Doll {
    fn new(body: Body) -> Self {
        Self {
            body,
            age: 0.,
            rebounded: false,
            held_back: false,
            inward: None,
        }
    }

    fn impulse(&self, [x, y, z]: [f64; 3]) -> [f64; 3] {
        // GOB121/127, NEAR128/129, GOB201/202. The horizontal impulses
        // vary between takes. Use their central estimate for this doll.
        // Seven BAL123, BAL284 and REDBAL284 arcs give medians of
        // 0.6871 from horizontal velocity / push and 1.2275 from
        // sqrt(2*g*rise) / lift. Use the central response. Repeated
        // casts vary; they do not identify an RNG distribution.
        let (horizontal, vertical) = match self.body {
            Body::Goblin => (0.65, 1.20),
            Body::Balrog => (0.69, 1.23),
        };
        [x * horizontal, y, z * vertical]
    }
}

#[derive(Clone, Copy, Debug)]
struct Inward {
    centre: f64,
    push: f64,
}

const STAY: &str = "monster/poongjintrainingroom/hmecagoblin/animation/stay.ani";
const DOWN: &str = "monster/poongjintrainingroom/hmecagoblin/animation/down.ani";
const RISE: &str = "monster/poongjintrainingroom/hmecagoblin/animation/sit.ani";
const HIT: &str = "monster/poongjintrainingroom/hmecagoblin/animation/damage1.ani";
const BACK: &str = "monster/poongjintrainingroom/hmecagoblin/animation/damage2.ani";
const BAL_STAY: &str = "monster/poongjintrainingroom/balrog/animation/stay.ani";
const BAL_DOWN: &str = "monster/poongjintrainingroom/balrog/animation/down.ani";
const BAL_RISE: &str = "monster/poongjintrainingroom/balrog/animation/sit.ani";
const BAL_HIT: &str = "monster/poongjintrainingroom/balrog/animation/damage1.ani";
const BAL_BACK: &str = "monster/poongjintrainingroom/balrog/animation/damage2.ani";

impl Target {
    pub fn set_mechanical_goblin(&mut self) {
        self.training = Some(Training::Doll(Doll::new(Body::Goblin)));
        self.fixed = false;
        // The union of stay.ani is a coarse bound for placement and HUD.
        // Collision below uses the individual boxes, never their union.
        self.hull = [
            if self.pose.dir == 1 { -23. } else { -35. },
            -15.,
            -11.,
            58.,
            30.,
            100.,
        ];
    }

    pub fn set_balrog(&mut self) {
        self.training = Some(Training::Doll(Doll::new(Body::Balrog)));
        self.fixed = false;
        self.hull = [
            if self.pose.dir == 1 { -58. } else { -51. },
            -12.,
            -8.,
            109.,
            24.,
            134.,
        ];
    }

    pub fn is_balrog(&self) -> bool {
        matches!(
            self.training,
            Some(Training::Doll(Doll {
                body: Body::Balrog,
                ..
            }))
        )
    }

    pub fn is_mobile_doll(&self) -> bool {
        matches!(self.training, Some(Training::Doll(_)))
    }

    /// GOB201/202, measured on damage1.ani relative to the foot pivot.
    /// Grab points at heights 60, 90, 135 put the pivot at 6, 36, 81.
    pub fn goblin_grip_height(&self) -> Option<f64> {
        matches!(
            self.training,
            Some(Training::Doll(Doll {
                body: Body::Goblin,
                ..
            }))
        )
        .then_some(54.)
    }

    pub(in crate::world) fn launch_velocity(&mut self, velocity: [f64; 3]) -> [f64; 3] {
        if let Some(Training::Doll(g)) = &mut self.training {
            *g = Doll::new(g.body);
            self.external = false;
            g.impulse(velocity)
        } else {
            velocity
        }
    }

    pub fn goblin_motion(&self) -> Option<(&'static str, i32)> {
        self.doll_motion().filter(|_| !self.is_balrog())
    }

    pub(super) fn doll_motion(&self) -> Option<(&'static str, i32)> {
        let Some(Training::Doll(g)) = self.training else {
            return None;
        };
        if g.body == Body::Balrog {
            // BAL123: cell 34 persists until the first landing, then
            // cell 35 through the rebound. Stay loops over six cells.
            return Some(match self.state {
                "air" if g.rebounded => (BAL_DOWN, 3),
                "air" => (BAL_DOWN, ((g.age / 100.) as i32).min(2)),
                "down" => (BAL_DOWN, 4),
                "rising" => (BAL_RISE, 0),
                "stun" | "idle" if g.inward.is_some() && g.age <= 290. => {
                    (if self.pose.dir < 0 { BAL_HIT } else { BAL_BACK }, 0)
                }
                "held" if g.held_back => (BAL_BACK, 0),
                "held" | "stun" => (BAL_HIT, 0),
                _ => (BAL_STAY, (g.age / 160.) as i32 % 6),
            });
        }
        Some(match self.state {
            "air" => {
                // The first cell is held through the ATK hit stop. Landing
                // restarts the last three cells at [lie frame] index 2.
                let from = if g.rebounded { 2 } else { 0 };
                let step = (g.age / 80.).ceil() as i32 - 1;
                (DOWN, (from + step.max(0)).min(4))
            }
            "down" => (DOWN, 4),
            "rising" => (RISE, 0),
            // The preceding hit pose is still visible at the second
            // and third contacts in GOB121/127/172 and NEAR173. This is
            // an observed lower bound, not additional stun or control.
            "stun" | "idle" if g.inward.is_some() && g.age <= 290. => {
                (if self.pose.dir < 0 { BACK } else { HIT }, 0)
            }
            "held" if g.held_back => (BACK, 0),
            "held" | "stun" => (HIT, 0),
            _ => (STAY, 0),
        })
    }

    pub(in crate::world) fn doll_react(&mut self, source: Pose, table: &AttackTable) -> bool {
        let Some(Training::Doll(g)) = &mut self.training else {
            return false;
        };
        *g = Doll::new(g.body);
        // GOB272x01: another inward hit on the exact pivot turns the
        // held victim away. The straight that follows is a back hit.
        let held = self.state == "held" && self.statuses.contains_key("overpower");
        g.held_back = held && self.pose.dir == source.dir && table.inner_custom.is_none();
        // Both reactions below replace the scenario's initial velocity.
        // Yield the movement clock too, otherwise even a zero velocity
        // keeps the first hurt cell and uses the generic bag's gravity.
        self.external = false;
        if !g.held_back {
            self.pose.dir = -source.dir;
        }
        if table.down || self.pose.z > 0. {
            self.state = "air";
            self.velocity = g.impulse([f64::from(source.dir) * table.push, 0., table.launch]);
        } else {
            self.state = "stun";
            self.velocity = [0.; 3];
            if let Some(offset) = table.inner_custom {
                // Moving closer by 34 changes the first displacement from
                // 20 to 54, followed in both cases by another 20 for push
                // 60. Reverse the reaction when already past the pivot.
                let centre = edge(source.x + f64::from(source.dir) * offset);
                let direction = if centre > self.pose.x {
                    1
                } else if centre < self.pose.x {
                    -1
                } else {
                    0
                };
                if direction != 0 {
                    self.pose.dir = -direction;
                    g.inward = Some(Inward {
                        centre,
                        push: f64::from(direction) * table.push / 3.,
                    });
                } else if held {
                    self.pose.dir = source.dir;
                }
            }
        }
        true
    }

    pub(super) fn doll_pull(&mut self, dt: f64) {
        let Some(Training::Doll(g)) = self.training else {
            return;
        };
        if let Some(inner) = g.inward
            && self.state == "stun"
            && !self.external
        {
            // NEAR173: the initial correction takes place during hit
            // stop, about 1.53 units/ms in the unclipped middle frames.
            let step = 1.5 * dt.min(self.freeze);
            self.pose.x += (inner.centre - self.pose.x).clamp(-step, step);
        }
    }

    pub(in crate::world) fn doll_step(&mut self, now: f64, dt: f64) -> bool {
        let Some(Training::Doll(g)) = &mut self.training else {
            return false;
        };
        if self.external || self.fixed {
            return false;
        }
        if self.state == "held" || self.statuses.contains_key("freeze") {
            return true;
        }
        g.age += dt;
        let (lie_ms, rise_ms) = match g.body {
            Body::Goblin => (80., 80.),
            Body::Balrog => (800., 150.),
        };
        let sec = dt / 1000.;
        match self.state {
            "air" => {
                // Camera-compensated GOB121 and GOB127 give 1489/1484 u/s².
                let held = ["stun", "immobile", "grab", "overpower"]
                    .iter()
                    .any(|s| self.statuses.contains_key(s));
                if !held {
                    self.pose.x = edge(self.pose.x + self.velocity[0] * sec);
                }
                self.pose.z = (self.pose.z + self.velocity[2] * sec - 750. * sec * sec).max(0.);
                self.velocity[2] -= 1500. * sec;
                if self.pose.z == 0. && self.velocity[2] <= 0. {
                    self.since = now;
                    g.age = 0.;
                    if !g.rebounded && self.velocity[2] < -1. {
                        g.rebounded = true;
                        self.velocity[2] *= -0.4;
                        self.velocity[0] *= 0.5;
                    } else {
                        self.state = "down";
                        self.velocity = [0.; 3];
                    }
                }
            }
            "stun" => {
                if let Some(inner) = g.inward {
                    // All eight slides reach rest 198..209 ms from the
                    // contact, including 90 ms of ATK pause.
                    let ease = |age: f64| 1. - (1. - (age / 120.).clamp(0., 1.)).powi(2);
                    self.pose.x = edge(self.pose.x + inner.push * (ease(g.age) - ease(g.age - dt)));
                }
                self.stun = (self.stun - dt).max(0.);
                if self.stun == 0. {
                    self.state = "idle";
                    self.since = now;
                }
            }
            "down" if g.age >= lie_ms => {
                self.state = "rising";
                g.age = 0.;
                self.since = now;
            }
            "rising" if g.age >= rise_ms => {
                self.state = "idle";
                g.age = 0.;
                self.since = now;
            }
            _ => {}
        }
        true
    }
}
