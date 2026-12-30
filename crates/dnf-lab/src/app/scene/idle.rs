//! Visual projection of the settled 7142 waiting poses. Actor-owned idle
//! companions have no hitboxes here. A live world object takes precedence.
use super::*;
use dnf_sim::world::World;

mod chaser;

struct Orb {
    object: u32,
    path: &'static str,
    pose: Pose,
}

// Short idle windows supply the local hover coordinates. Repeat the sampled
// drift with linear interpolation, without retiming the ANI or its children.
fn drift(ms: f64, step: f64, samples: &[i16]) -> f64 {
    let tick = ms.max(0.) / step;
    let i = tick as usize % samples.len();
    let a = f64::from(samples[i]);
    let b = f64::from(samples[(i + 1) % samples.len()]);
    (a + (b - a) * tick.fract()).round()
}

pub(super) fn dragon_height(ms: f64) -> f64 {
    drift(ms, 80., &[73, 71, 70, 69, 70, 70, 70, 72])
}

/// Approximate the idle trajectories from passive_before positions. The first
/// observed offsets set the phases. The two Nen directions have opposite tilt.
/// The longer 1:1:2/5/6/13 windows show periods of about 912–914 ms.
pub(super) fn orbit(p: Pose, ms: f64, x: f64, y: f64, dir: i32, nen: bool) -> Pose {
    let (rx, ry, period) = if nen {
        (59., 17., 913.)
    } else {
        (60., 30., 1800.)
    };
    let phase = (y / ry).atan2(x / rx);
    let (sin, cos) = (phase - f64::from(dir) * std::f64::consts::TAU * ms / period).sin_cos();
    let height = if nen {
        50. - (39. * cos).round() * f64::from(dir)
    } else {
        70.
    };
    Pose {
        x: p.x + f64::from(p.dir) * (rx * cos).round(),
        y: p.y + (ry * sin).round(),
        z: p.z + height,
        dir: p.dir * dir,
    }
}

fn orbits(role: (u32, u32), p: Pose, ms: f64) -> Vec<Orb> {
    let mut out = Vec::new();
    let mut add = |object, path, x: f64, y: f64, dir: i32| {
        out.push(Orb {
            object,
            path,
            pose: orbit(p, ms, x, y, dir, object != 25735),
        });
    };
    match role {
        (7, 1) => {
            let path = "passiveobject/character/fighter/animation/atspiralnen/spiralnen.ani";
            add(21085, path, -50., 9., -1);
            add(21085, path, -44., 11., -1);
            add(21085, path, 7., 17., 1);
            add(21085, path, 36., 13., -1);
            add(21085, path, -57., 5., 1);
        }
        (6, 3) => {
            add(
                25735,
                "passiveobject/character/thief/animation/kurvejade/firejewels_fire_02.ani",
                25.,
                -27.,
                1,
            );
            add(
                25735,
                "passiveobject/character/thief/animation/kurvejade/darkjewels_fire_02.ani",
                -59.,
                1.,
                1,
            );
            add(
                25735,
                "passiveobject/character/thief/animation/kurvejade/lightjewels_fire_02.ani",
                32.,
                23.,
                1,
            );
        }
        _ => {}
    }
    out.sort_by(|a, b| a.pose.y.total_cmp(&b.pose.y));
    out
}

impl<'a> StageView<'a> {
    pub(super) fn ground_actor(&mut self, session: &'a Session) {
        let w = session.world();
        let actor = w.actor();
        let ms = w.time() - actor.pose_since;
        let key = w.selection().key;
        if (key.job, key.branch) == (3, 3)
            && w.flag("liveChaser")
            && let Some(body) = ground_motion(session)
            && actor.gait == Gait::Idle
        {
            // The paid input takes over the one resident 25223. Rendering
            // ground_pose here as well would restore a second, permanent orb.
            self.ground_layer(body, actor.pose, ms, 1.);
            if !w.objects().iter().any(|o| o.track.object == Some(25223))
                && !body.layers.iter().any(|l| l.clip == chaser::LOOP)
            {
                chaser::draw(self, w);
            }
        } else {
            self.idle(ms, session);
        }
    }

    pub(super) fn ground_pose(
        &mut self,
        key: SkillKey,
        body: &'a MotionScript,
        p: Pose,
        ms: f64,
        world: Option<&World>,
    ) {
        // The empty-room 123 input is refused. Its original 25223 remains
        // present throughout the observed rest animation.
        let recovering = (key.job, key.branch) == (3, 3) && world.is_some_and(|w| {
            let at = w.var("shiftRecovery");
            at > 0. && w.actor().pose_since == at && w.time() - at < 300.
                && w.actor().gait == Gait::Idle
        });
        let resting = (key == SkillKey::new(3, 3, 123) || key == roar::KEY || recovering)
            && body.id == "character/mage/animation/rest.ani"
            || key == dragon::KEY && body.id == "character/knight/animation/rest.ani"
            // The local Rest binding has no HS-1 children. Never overlay
            // the pair on Mechanic_3rd_Body, which already includes both.
            || key == hs1::KEY
                && body.id == "character/gunner/animation/rest.ani"
                && body.layers.is_empty()
                && world.is_some_and(|w| w.flag("liveHS1Empty"));
        if !body.id.ends_with("/stay.ani") && !resting {
            self.ground_layer(body, p, ms, 1.);
            return;
        }
        let objects = world.map_or(&[][..], World::objects);
        if key.profession() == hs1::KEY.profession()
            && !objects.iter().any(|o| o.track.object == Some(25700))
            && !body
                .layers
                .iter()
                .any(|l| l.clip == hs1::HOLOGRAM || l.clip == hs1::HAPPY)
        {
            hs1::draw(self, body, p, ms, world.and_then(hs1::sample));
            return;
        }
        // Each passive_before pose is relative to (613, 255, 0), facing right.
        // Keep each ANI's local clock independent of the body's loop period.
        let draw = |view: &mut Self, object: u32, path: &str, pose, scale| {
            // Stored Chasers occupy later slots alongside the initial
            // one. Only its explicit consumption hides the first slot.
            if (object != 25223 && objects.iter().any(|o| o.track.object == Some(object)))
                || body.layers.iter().any(|l| l.clip == path)
            {
                return;
            }
            let Some(m) = view.scripts.motion(path) else {
                view.warning
                    .get_or_insert_with(|| format!("{key} 缺少待机子层 {path}"));
                return;
            };
            view.ground_layer(m, pose, ms, scale);
        };
        let part = |view: &mut Self, object, path: &str, [x, y, z]: [f64; 3], scale| {
            let pose = Pose {
                x: p.x + x * f64::from(p.dir),
                y: p.y + y,
                z: p.z + z,
                ..p
            };
            draw(view, object, path, pose, scale);
        };
        let role = (key.job, key.branch);
        let orbs = orbits(role, p, ms);
        let split = orbs.partition_point(|o| o.pose.y < p.y);
        for o in &orbs[..split] {
            draw(self, o.object, o.path, o.pose, 1.);
        }
        match role {
            (6, 2) => {
                // Continue the measured 50 ms descent back to the start.
                let z = drift(ms, 50., &[1, 0, 0, 1, 2, 3, 4, 5, 6, 7, 7, 6, 5, 4, 3, 2]);
                part(
                    self,
                    25012,
                    "passiveobject/character/thief/animation/ballacre/stay_normal.ani",
                    [-30., -1., z],
                    1.,
                );
            }
            // child_present layer -10001 on the actor (entity 0).
            (13, 1) => part(
                self,
                0,
                "character/demoniclancer/effect/animation/demoniclancerelease/demoniclancerelease_stay.ani",
                [0.; 3],
                1.,
            ),
            (13, 3) => {
                // The third lance finishes materializing during the sample.
                // Only the final, stationary set is shown here.
                for i in 1..=3 {
                    let path = format!(
                        "passiveobject/character/demoniclancer/animation/servantlance/servantlance{i}stay_00.ani"
                    );
                    part(
                        self,
                        26560 + i,
                        &path,
                        [-80. + 20. * f64::from(i), -10., 80.],
                        0.8,
                    );
                }
            }
            (14, 3) => {
                // Six separate rosaries at y = 254. Their Stand ANIs index
                // the weapon art themselves, independently of pg_body.
                let beads = [
                    (-39, 38),
                    (-52, 63),
                    (-49, 83),
                    (-33, 94),
                    (-21, 73),
                    (-21, 53),
                ];
                for (i, (x, z)) in beads.into_iter().enumerate() {
                    let path = format!(
                        "passiveobject/character/priest/animation/atrosarybead/stand/stand_{}.ani",
                        i + 1
                    );
                    part(self, 25239, &path, [x.into(), -1., z.into()], 1.);
                }
            }
            (16, 1) => part(
                self,
                109109796,
                "passiveobject/character/archer/animation/sensation/miniamplifiersidestand_00.ani",
                [60., -1., 45.],
                1.,
            ),
            (16, 2) => part(
                self,
                109114173,
                "passiveobject/character/archer/animation/setupattack/buffenableloopback_00.ani",
                [0., 0., 45.],
                1.,
            ),
            (16, 3) => part(
                self,
                109117515,
                "passiveobject/character/archer/animation/hawkeye/falkewait.ani",
                [-60., 0., 150.],
                1.,
            ),
            (16, 5) => part(
                self,
                109128737,
                "passiveobject/character/archer/animation/doublehelix/doublehelixbuffredloopback_00.ani",
                [0.; 3],
                1.,
            ),
            _ => {}
        }
        if recovering
            && let Some(appear) = self.scripts.motion("character/mage/animation/warpondamagebmappear_body.ani")
        {
            // Hold the last cel without occupying an actor stage. Movement,
            // attack and jump can replace the recovery pose immediately.
            self.ground_layer(appear, p, 150., 1.);
        } else {
            self.ground_layer(body, p, ms, 1.);
        }
        for o in &orbs[split..] {
            draw(self, o.object, o.path, o.pose, 1.);
        }
        match role {
            (3, 3) if !world.is_some_and(|w| w.flag("spentResident") || w.last_cast_start(10).is_some()) => {
                let x = drift(
                    ms,
                    60.,
                    &[-28, -29, -29, -30, -30, -31, -31, -32, -31, -31, -30, -30],
                );
                let z = drift(ms, 60., &[62, 62, 61, 59, 57, 58, 60, 63, 62, 60, 58, 59]);
                part(self, 25223, chaser::LOOP, [x, 5., z], 1.);
            }
            (3, 5) => part(self, 26710, roar::IDLE, [70., 1., 0.], 1.),
            (12, 4) => part(self, 26360, dragon::STAY, [-55., 1., dragon_height(ms)], 1.),
            (16, 2) => part(
                self,
                109114172,
                "passiveobject/character/archer/animation/setupattack/buffenableloopfront_00.ani",
                [0., 0., 45.],
                1.,
            ),
            (16, 5) => part(
                self,
                109125601,
                "passiveobject/character/archer/animation/doublehelix/doublehelixbuffredloopfront_00.ani",
                [0.; 3],
                1.,
            ),
            _ => {}
        }
    }
}
