//! Independent attacks of the greater spirits called by the ring.
use super::*;

pub(super) fn murker(w: &World, t: &Track, out: &mut Vec<Command>) {
    let n = t.value("scythe") as usize;
    let elapsed = wait::elapsed(w, t);
    if n == 0 && elapsed < 2365. {
        return;
    }
    let Some(&due) = [0., 803., 1285., 2312.].get(n) else {
        return;
    };
    if w.now() - t.value("swarmAt") < due {
        return;
    }
    let p = formation(w, t);
    let target = acquire(w, p);
    if n == 0 {
        let Some((i, q)) = target else { return };
        // The swarm stays beyond the original target while the spirit
        // starts its own overhead strike, slash and next overhead strike.
        let dir = if q.x < p.x { -1 } else { 1 };
        let mut swarm = Spawn::new(30573, "")
            .hide()
            // The summon command carries 4000. Only two receiver
            // callbacks are visible before the capture ends.
            .life(4000.)
            .at(
                (q.x - t.pose.x) * f64::from(dir) + 67.,
                q.y - t.pose.y,
                10. - t.pose.z,
            )
            .on(When::Enter, Command::Local("victim", i as f64));
        swarm.face = Some(dir * t.pose.dir);
        out.push(Command::Local("swarmAt", w.now()));
        out.push(swarm.into());
    } else if let Some((i, _)) = target {
        out.push(Command::Targeted(i, Strike::contact_only()));
    }
    // A missed scythe strike must not be queued for the next arrival.
    out.push(Command::Local("scythe", (n + 1) as f64));
}

pub(super) fn swarm(w: &World, t: &Track, out: &mut Vec<Command>) {
    // Both observed pulses were non-collision calls on the same receiver.
    let n = t.value("pulse");
    if n >= 2. || w.now() - t.start < (n + 1.) * 1000. {
        return;
    }
    out.push(Command::Local("pulse", n + 1.));
    let i = t.value("victim") as usize;
    if let Some(b) = w.targets().get(i)
        && b.hp > 0
        && b.mode != "immune"
        && (t.pose.x - b.pose.x).abs() <= 80.
        && (t.pose.y - b.pose.y).abs() <= 50.
    {
        out.push(Command::Targeted(i, Strike::contact_only()));
    }
}

const WARNING: &str = "passiveobject/common/animation/magictargetwarning.ani";

// Each warning owns its child and retains the marked ground position.
fn mark(t: &Track, q: Pose, dir: i32, rate: f64, child: Spawn) -> Command {
    let life = 1000. / rate;
    let mut warning = Spawn::new(48012, "")
        .path(WARNING)
        .rate(rate)
        .life(life)
        .at((q.x - t.pose.x) * f64::from(dir), q.y - t.pose.y, -t.pose.z);
    warning.face = Some(dir * t.pose.dir);
    warning.on(When::Time(life - 5.), child).into()
}

pub(super) fn glaerin(w: &World, t: &Track, out: &mut Vec<Command>) {
    let n = t.value("marker") as usize;
    let Some(&due) = [2905., 2958., 3010., 3508., 4514.].get(n) else {
        return;
    };
    if wait::elapsed(w, t) < due + t.value("waited") {
        return;
    }
    let p = formation(w, t);
    let (mut q, dir) = if matches!(n, 1 | 2) {
        (
            Pose {
                x: t.value("lineX"),
                y: t.value("lineY"),
                ..p
            },
            t.value("lineDir") as i32,
        )
    } else {
        let Some((_, q)) = acquire(w, p) else { return };
        if n == 0 || wait::elapsed(w, t) - due - t.value("waited") > w.base_step() {
            out.push(Command::Local(
                "waited",
                (wait::elapsed(w, t) - due).max(0.),
            ));
        }
        (q, if q.x < p.x { -1 } else { 1 })
    };
    if n < 3 {
        // Three separate visual bolts share a single expanding attack box.
        if n == 0 {
            q.x += 22. * f64::from(dir);
            out.push(Command::Local("lineX", q.x));
            out.push(Command::Local("lineY", q.y));
            out.push(Command::Local("lineDir", f64::from(dir)));
        }
        q.x += 75. * n as f64 * f64::from(dir);
        let mut art = Spawn::new(30562, "")
            .hide()
            .life(689.)
            .scale([0.8, 1., 1.5][n]);
        art.face = Some(-1);
        out.push(mark(t, q, dir, 1., art));
        if n == 0 {
            let hit = Spawn::new(30562, "")
                .hide()
                .life(532.)
                .strike(Strike::contact_only().pulses(3, 178.));
            out.push(mark(t, q, dir, 1., hit));
        }
    } else {
        // Both warning payloads identify 30560. The earlier attack-first
        // samples show its second pulse before the end of the window.
        let mut bolt = Spawn::new(30560, "").hide().life(503.).strike(
            Strike::contact_only()
                .area([-65., -30., -50., 130., 60., 700.])
                .pulses(2, 250.),
        );
        bolt.face = Some(-1);
        out.push(mark(t, q, dir, 1., bolt));
    }
    out.push(Command::Local("marker", (n + 1) as f64));
}

pub(super) fn lightning_box(t: &Track, out: &mut Vec<Command>) {
    let p = t.pose;
    // Wall-clock changes include the observed pause on the first strike.
    let (width, height) = if t.elapsed < 110. {
        (60., 7007.)
    } else if t.elapsed < 120. {
        (132., 700.)
    } else {
        (272., 700.)
    };
    let area = bounds(
        [-65., -30., -50., width, 60., height],
        VolumeOrigin::new(p.x, p.y, p.z, p.dir),
    );
    out.push(Command::Fields(vec![area]));
}

// The common opener is three staggered spears, a direct wind strike,
// then three independently falling blocks at the marked position.
pub(super) fn aquarius(w: &World, t: &Track, out: &mut Vec<Command>) {
    let n = t.value("iceAttack") as usize;
    let Some(&due) = [2729., 2803., 2878., 3450., 4160.].get(n) else {
        return;
    };
    let age = wait::elapsed(w, t);
    if age < due + t.value("waited") {
        return;
    }
    let p = formation(w, t);
    let target = acquire(w, p);
    if n < 3 {
        let (x, y, dir) = if n == 0 {
            let Some((_, q)) = target else { return };
            let dir = if q.x < p.x { -1 } else { 1 };
            out.push(Command::Local("aimX", q.x));
            out.push(Command::Local("aimY", q.y));
            out.push(Command::Local("aimDir", f64::from(dir)));
            if age - due > w.base_step() {
                out.push(Command::Local("waited", age - due));
            }
            (q.x, q.y, dir)
        } else {
            (t.value("aimX"), t.value("aimY"), t.value("aimDir") as i32)
        };
        // Frame 9 releases the spear. The preceding frames have no box.
        let mut spear = Spawn::new(30574, "")
            .hide()
            .life(600.)
            .at(
                (x - t.pose.x) * f64::from(dir) - [48., 48., 63.][n],
                y + 1. - t.pose.y,
                [65., 110., 88.][n] - t.pose.z,
            )
            .strike(
                Strike::contact_only()
                    .area([-17., -10., -16., 40., 20., 30.])
                    .window(374., 600.),
            );
        spear.face = Some(dir * t.pose.dir);
        spear.waypoints = vec![(374., [0.; 3]), (600., [180.8, 0., 0.])];
        out.push(spear.into());
    } else if let Some((i, q)) = target {
        if n == 3 {
            out.push(Command::Targeted(i, Strike::contact_only()));
        } else {
            let dir = if q.x < p.x { -1 } else { 1 };
            for z in [120., 240., 360.] {
                let ground = 405. + z / 0.6;
                let mut block = Spawn::new(30561, "")
                    .hide()
                    .life(ground)
                    .at(0., 0., z)
                    .strike(
                        Strike::contact_only()
                            .area([-50., -30., -2., 100., 60., 150.])
                            .window(405., ground),
                    );
                block.face = Some(-1);
                block.waypoints = vec![(405., [0.; 3]), (ground, [0., 0., -z])];
                out.push(mark(t, q, dir, 2., block));
            }
        }
    }
    out.push(Command::Local("iceAttack", (n + 1) as f64));
}

// The common sequence alternates two vertical cuts with two slashes.
// Only a vertical cut sends out a separate stationary fire wave.
pub(super) fn finish_cut(w: &World, t: &Track, out: &mut Vec<Command>) {
    let cut = t.value("cutAt");
    if cut > 0. && w.now() >= cut {
        out.push(Command::Local("cutAt", 0.));
        if let Some((i, _)) = acquire(w, formation(w, t))
            && i == t.value("cutTarget") as usize
        {
            out.push(Command::Targeted(i, Strike::contact_only()));
        }
    }
}
pub(super) fn flame_hulk(w: &World, t: &Track, out: &mut Vec<Command>) {
    finish_cut(w, t, out);
    let n = t.value("sword") as usize;
    let Some(&due) = [2007., 2640., 3684., 4320.].get(n) else {
        return;
    };
    let age = wait::elapsed(w, t);
    if age < due + t.value("waited") {
        return;
    }
    let p = formation(w, t);
    if let Some((i, q)) = acquire(w, p) {
        if n == 0 && age - due > w.base_step() {
            out.push(Command::Local("waited", age - due));
        }
        // The wave can register before the cut settles. Start both clocks
        // on attack selection, so the cut need not hit to release the wave.
        let vertical = n == 0 || n == 2;
        out.push(Command::Local(
            "cutAt",
            w.now() + if vertical { 292. } else { 175. },
        ));
        out.push(Command::Local("cutTarget", i as f64));
        if vertical {
            // Freeze the release point before scheduling. In the observed
            // two-cycle sequence the spirit turns at the second crossing.
            let side = if q.x < p.x { -1 } else { 1 };
            let origin = Pose {
                x: q.x - if n == 0 { 27. } else { 7. } * f64::from(side),
                y: q.y,
                z: 123.,
                dir: if n == 0 { side } else { -side },
            };
            let wave = Spawn::new(30564, "")
                .from(origin)
                .hide()
                .life(550.)
                .strike(Strike::contact_only().area([2., -10., -99., 125., 20., 240.]));
            out.push(Command::Schedule(w.now() + 382., vec![wave.into()]));
        }
    } else if n == 0 {
        return;
    }
    out.push(Command::Local("sword", (n + 1) as f64));
}
