//! Summoner-specific actions and their independent follow-up attacks.
use super::*;
mod aukuso;
mod dark_lunacy;
mod dismiss;
mod eclipse_fall;
mod greater;
mod louise;
pub(crate) mod moonshade;
mod rage;
mod ramos;
mod sticky_throw;
mod wait;

pub(super) fn prepare(w: &World, p: &mut Plan, selected: Request) -> Result<(), &'static str> {
    if p.request.key.id == 85 {
        return dark_lunacy::prepare(w, p);
    }
    if p.request.key.id == 94 {
        return moonshade::prepare(w, p);
    }
    if p.request.key.id == 96 {
        return ramos::prepare(w, p);
    }
    if p.request.key.id == 129 {
        return dismiss::prepare(w, p);
    }
    if p.request.key.id == 168 {
        return sticky_throw::prepare(p);
    }
    if p.request.key.id == 302 {
        return wait::prepare(w, p);
    }
    if p.request.key.id == 312 {
        return rage::prepare(w, p);
    }
    if p.request.key.id == 314 {
        return eclipse_fall::prepare(w, p);
    }
    if p.request.key.id == 393 {
        // Only the body collision stops the caster. The old duration
        // included that stop even when the opening missed.
        let [first, beam] = p.stages.as_mut_slice() else {
            return Err("invalidRule");
        };
        first.duration = Some(776.);
        for (_, op) in &mut first.cues {
            if let Command::Install(hit) = op {
                hit.pause = Some(60.);
                hit.close -= 60.;
            }
        }
        // The closing flash keeps its absolute time even when the beam
        // and explosion begin sixty milliseconds earlier in an empty room.
        for (when, op) in &mut beam.cues {
            if matches!(op, Command::Effect(fx) if fx.name.ends_with("/highestecheverrae_08.ani")) {
                *when = When::Enter;
                *op = Command::Schedule(w.now() + 2041., vec![op.clone()]);
            }
        }
    }
    if p.request.key.id == 394 {
        // Only the two later attacks are unconditional area objects.
        // The first is a direct hit issued at the attack3 cue.
        let attack = p.stages.get_mut(1).ok_or("invalidRule")?;
        let (_, op) = attack
            .cues
            .iter_mut()
            .find(|(_, op)| matches!(op, Command::Spawn(o) if o.id == 30582))
            .ok_or("invalidRule")?;
        *op = Command::Local("delarionSignal", 1.);
        // The objects live for half a second, but perform a single
        // room query on their initial update.
        for (_, op) in &mut attack.cues {
            if let Command::Spawn(o) = op
                && matches!(o.id, 109071987 | 109071988)
            {
                for (_, cue) in &mut o.stage.cues {
                    if let Command::Install(hit) = cue {
                        hit.close = hit.open + w.base_step();
                    }
                }
            }
        }
    }
    if p.request.key.id == 310 {
        // Kuruta keeps the observed preset in the ring and in other
        // members' demonstrations. Only his own option overrides it.
        let mut applied = selected.key.id == 310;
        let owner = p
            .autonomous
            .iter_mut()
            .filter_map(|op| match op {
                Command::Schedule(_, actions) => Some(actions),
                _ => None,
            })
            .flatten()
            .filter_map(|op| match op {
                Command::Spawn(unit) if unit.stage.summon => unit.request.as_mut(),
                _ => None,
            });
        for unit in owner {
            if unit.key == selected.key {
                unit.variant = selected.variant;
                applied = true;
            } else if unit.key.id == 311 {
                unit.variant = 2;
            }
        }
        if !applied {
            return Err("linkedActive");
        }
        for id in 21..=24 {
            p.autonomous.push(spirit_cooldown(p.request, id)?);
        }
    }
    if p.request.key.id == 30 {
        let [buff] = p.stages.as_mut_slice() else {
            return Err("invalidRule");
        };
        buff.name = "summonFollowCast".into();
        buff.rate = Some(4.582);
        buff.duration = None;
        for (when, op) in &mut buff.cues {
            if let Command::Effect(fx) = op {
                let start = fx.name.ends_with("selfbuff_start.ani");
                *when = if start { When::Enter } else { When::Time(86.) };
                fx.rate = Some(4.582);
                fx.life = Some(if start { 86. } else { 218. });
            }
        }
    }
    if p.request.key.id == 315 {
        // The button's two-second timer and the individual contracts
        // are independent. Dismissal does not refresh those contracts.
        let mut available = false;
        for id in 21..=24 {
            if w.cooldown(id) > 0.
                || w.objects().iter().any(|o| {
                    let t = &o.track;
                    t.stage.summon
                        && t.request().key == p.request.key.profession().skill(id)
                        && t.value("dismissAt") == 0.
                })
            {
                continue;
            }
            lesser_spirit(w, p, id)?;
            available = true;
        }
        if !available {
            return Err("cooldown");
        }
    }
    if p.request.key.id == 20 {
        // Last observed refusal was 2297 ms after the first request.
        // This is a lower bound, not a measured recharge time.
        p.cost.cooldown = p.cost.cooldown.max(2300.);
        let [lash] = p.stages.as_mut_slice() else {
            return Err("invalidRule");
        };
        let motion = w
            .library()
            .timed_motion(p.request.key, &lash.motion, lash.rate.unwrap_or(1.), None)
            .ok_or("missingMotion")?;
        // Slot 4 is replaced by 45 during a single collision. The recorded
        // delayed objects come from that victim, never from an empty swing.
        lash.cues.retain(|(_, op)| {
            !matches!(
                op,
                Command::Install(_) | Command::Timeline(_) | Command::Local("liveWindows", _)
            )
        });
        let mut whip = Strike::new("45", "").pause(0.);
        whip.stagger = Some(3.);
        whip.open = motion.frame_start(3);
        whip.close = motion.frame_start(6);
        lash.cues.push((When::Frame(3), Command::Install(whip)));
    }
    Ok(())
}

fn spirit_cooldown(r: Request, id: u32) -> Result<Command, &'static str> {
    let spirit = six_profession_catalog()
        .find(r.key.profession().skill(id))
        .ok_or("invalidSummon")?;
    let ms = lerp_pair(&spirit.cooldown, spirit.level, spirit.maximum).ok_or("invalidRule")?;
    Ok(Command::Cooldown(id, ms as f64))
}

// A wink calls the elemental spirits at a fixed distance, with no target
// requirement. Their preparations also occur in the Ring of Domination.
fn lesser_spirit(w: &World, p: &mut Plan, id: u32) -> Result<(), &'static str> {
    let &(_, template, family, height) = ring::SOURCES
        .iter()
        .find(|s| s.0 == id)
        .ok_or("invalidSummon")?;
    let path = format!("monster/spirit/mage{family}spirit/animation/summon.ani");
    let mut source = p.request;
    source.key.id = id;
    let animation = w
        .library()
        .motion(p.request.key, &path, 1.)
        .ok_or("missingMotion")?;
    let mut unit = Spawn::new(template, "")
        .source(source)
        .hide()
        .at(0., 0., height)
        .life(f64::INFINITY);
    unit.stage.summon = true;
    let mut preparation = Spawn::new(48024, "")
        .source(source)
        .path(path)
        .at(100., 0., 0.)
        .rate(1.)
        .life(animation.clock.duration_ms)
        .on(When::Exit, unit);
    preparation.stage.start_frame = 1;
    let wink = p.stages.get_mut(1).ok_or("invalidRule")?;
    wink.cues
        .push((When::Enter, spirit_cooldown(p.request, id)?));
    wink.cues.push((When::Enter, preparation.into()));
    Ok(())
}

// Summon damage is reported directly against the unit, independently
// of the caster's current skill.
fn at_landing(w: &World, t: &Track, out: &mut Vec<Command>) {
    for i in overlapping_targets(w, t) {
        let mut hit = Strike::new("", "").pause(0.);
        hit.contact_only = true;
        out.push(Command::Targeted(i, hit));
    }
}

// Position commands are applied after rule dispatch. Resolve the new
// formation now so contact checks don't use the old summoning location.
fn formation(w: &World, t: &Track) -> Pose {
    let mut p = t.pose;
    if t.value(FOLLOW) != 0. {
        p.x = w.actor().pose.x + t.value("followDX");
        p.y = w.actor().pose.y + t.value("followDY");
    }
    p
}

fn overlapping_targets<'a>(w: &'a World, t: &Track) -> impl Iterator<Item = usize> + 'a {
    let p = formation(w, t);
    // Ring placements include a 300-unit horizontal gap and a 73-unit
    // lane offset. These are observed pursuit distances, not hit boxes.
    // The wink still requires overlap at the landing.
    let pursue = t.stage.name == ring::MEMBER && matches!(t.skill(), 21..=25 | 311);
    w.targets()
        .iter()
        .enumerate()
        .filter_map(move |(i, target)| {
            let q = target.pose;
            let b = bounds(target.hurt(), VolumeOrigin::new(q.x, q.y, q.z, 1));
            (target.hp > 0
                && target.mode != "immune"
                && (((b[0]..=b[3]).contains(&p.x) && (b[1]..=b[4]).contains(&p.y))
                    || (pursue && (p.x - q.x).abs() <= 300. && (p.y - q.y).abs() <= 73.))
                && (b[2]..=b[5]).contains(&p.z))
            .then_some(i)
        })
}

// Use the observed alternating sequence for practice. The ice wave stays
// where the target was when the wave formed and can miss a moving target.
fn naias(w: &World, t: &Track, out: &mut Vec<Command>) {
    let n = t.value("spiritPulse") as u32;
    let due = 2015. + 1660. * f64::from(n / 2) + if n % 2 == 0 { 240. } else { 932. };
    if wait::elapsed(w, t) < due {
        return;
    }
    out.push(Command::Local("spiritPulse", f64::from(n + 1)));
    if n % 2 == 0 {
        at_landing(w, t, out);
    } else if let Some(i) = overlapping_targets(w, t).next() {
        let q = w.targets()[i].pose;
        let mut hit = Strike::new("", "").pause(0.);
        hit.contact_only = true;
        let mut wave = Spawn::new(30380, "")
            .path("passiveobject/monster/spirit/animation/icewave1.ani")
            .at(
                (t.pose.x - q.x) * f64::from(t.pose.dir),
                q.y - t.pose.y,
                -t.pose.z,
            )
            .strike(hit);
        wave.face = Some(-1);
        out.push(wave.into());
    }
}

const FOLLOW: &str = "summonFollow";

// Ring samples resolve Hodor's bomb and its explosion separately. The
// stones likewise have independent identities, even in the five-way shot.
fn hodor(w: &World, t: &Track, out: &mut Vec<Command>) {
    let n = t.value("hodorAction") as usize;
    let Some(&due) = [2608., 3108., 3608., 3808., 4008., 4760.].get(n) else {
        return;
    };
    let age = wait::elapsed(w, t);
    if age < due + t.value("waited") {
        return;
    }
    let Some(i) = overlapping_targets(w, t).next() else {
        return;
    };
    let q = w.targets()[i].pose;
    if n == 0 && age - due > w.base_step() {
        out.push(Command::Local("waited", age - due));
    }
    out.push(Command::Local("hodorAction", (n + 1) as f64));
    let dir = if q.x < t.pose.x { -1 } else { 1 };
    let shot = |id| {
        Spawn::new(id, "")
            .hide()
            .life(6.)
            .strike(Strike::contact_only().area([-10., -10., -10., 20., 20., 20.]))
    };
    if n == 0 {
        let blast = Spawn::new(30371, "").hide().life(608.).strike(
            Strike::contact_only()
                .area([-90., -16., -28., 180., 31., 51.])
                .window(0., 300.),
        );
        let mut bomb = shot(30370)
            .at(
                (t.pose.x - q.x) * f64::from(dir) + 39.,
                q.y - t.pose.y,
                60. - t.pose.z,
            )
            .on(When::Enter, blast);
        bomb.face = Some(-dir * t.pose.dir);
        out.push(bomb.into());
    } else if n < 5 {
        let mut stone = shot(30372).at(
            (q.x - t.pose.x) * f64::from(dir) + 1.,
            q.y - t.pose.y,
            60. - t.pose.z,
        );
        stone.face = Some(dir * t.pose.dir);
        for _ in 0..if n == 1 { 5 } else { 1 } {
            out.push(stone.clone().into());
        }
    } else {
        out.push(Command::Targeted(i, Strike::contact_only()));
    }
}

// Common stationary sequence, timed from Kuruta's own placement. The
// extra VP2 resolution on the player is not a second hit on the bag.
fn kuruta(w: &World, t: &Track, out: &mut Vec<Command>) {
    let n = t.value("tauAttack") as usize;
    let wallop = t.variant() == 2;
    let start = if wallop {
        [2015., 2857., 3513., 4552.][n % 4] + 3373. * (n / 4) as f64
    } else {
        // The second slash starts before the window closes. Use the
        // same windup as the first, without inferring a full repeat cycle.
        let Some(&start) = [2010., 3274., 3930., 4968.].get(n) else {
            return;
        };
        start
    };
    let age = wait::elapsed(w, t);
    let delay = t.value("waited");
    if age < start + delay {
        return;
    }
    let pattern = [3, 2, 1, 1][n % 4];
    if t.value("tauPattern") == 0. {
        let Some(i) = overlapping_targets(w, t).next() else {
            return;
        };
        if age - start - delay > w.base_step() {
            out.push(Command::Local("waited", age - start));
        }
        out.push(Command::Local("tauPattern", f64::from(pattern)));
        out.push(Command::Local("tauTarget", i as f64));
        return;
    }
    let windup = match pattern {
        3 if wallop => 391.,
        3 => 305.,
        2 => 173.,
        _ => 233.,
    };
    if age < start + delay + windup {
        return;
    }
    out.push(Command::Local("tauPattern", 0.));
    out.push(Command::Local("tauAttack", (n + 1) as f64));
    let i = t.value("tauTarget") as usize;
    if overlapping_targets(w, t).any(|target| target == i) {
        out.push(Command::Targeted(i, Strike::contact_only()));
    }
}

// In the ring tests the stationary bag was 200 units from Sandor.
// Alternate the two observed sword attacks, starting with the thrust.
fn sandor(w: &World, t: &Track, out: &mut Vec<Command>) {
    let n = t.value("swordAttack") as u32;
    let due = 2240. + 1810. * f64::from(n / 2) + 744. * f64::from(n % 2);
    if wait::elapsed(w, t) < due {
        return;
    }
    out.push(Command::Local("swordAttack", f64::from(n + 1)));
    let p = formation(w, t);
    for (i, b) in w.targets().iter().enumerate() {
        let q = b.pose;
        let hurt = bounds(b.hurt(), VolumeOrigin::new(q.x, q.y, q.z, 1));
        if (q.x - p.x).abs() <= 200.
            && (hurt[1]..=hurt[4]).contains(&p.y)
            && (hurt[2]..=hurt[5]).contains(&p.z)
        {
            let mut strike = Strike::new("", "").pause(0.);
            strike.contact_only = true;
            out.push(Command::Targeted(i, strike));
        }
    }
}
// The same autonomous laser occurs with all three linked options. Four
// real-time pulses share one stationary volume, even after the caster turns.
fn echeverria(w: &World, t: &Track, out: &mut Vec<Command>) {
    if wait::elapsed(w, t) < 4060. || t.value("laser") != 0. {
        return;
    }
    let p = formation(w, t);
    let Some(b) = w.targets().iter().find(|b| {
        let q = b.pose;
        let hurt = bounds(b.hurt(), VolumeOrigin::new(q.x, q.y, q.z, 1));
        b.hp > 0
            && b.mode != "immune"
            && (p.x - q.x).abs() <= 200.
            && (hurt[1]..=hurt[4]).contains(&p.y)
            && hurt[2] <= 112.
            && hurt[5] >= 32.
    }) else {
        return;
    };
    let dir = if b.pose.x < p.x { -1 } else { 1 };
    // The lord approaches before firing. Across 31 captures the beam
    // origin was 90–112 units from the bag, median 104.
    let mut laser = Spawn::new(30555, "")
        .path("passiveobject/monster/spikeking/animation/laserattackbox.ani")
        .at(
            (b.pose.x - t.pose.x) * f64::from(dir) - 104.,
            b.pose.y - t.pose.y,
            60. - t.pose.z,
        )
        .strike(Strike::contact_only().pulses(4, 101.))
        .life(510.)
        .frame_boxes();
    laser.face = Some(dir * t.pose.dir);
    out.push(Command::Local("laser", 1.));
    out.push(laser.into());
}

// Acquire the stationary bag in the observed lane. The MOB's walk and
// turn are not actor movement commands and must not move the caster.
fn acquire(w: &World, p: Pose) -> Option<(usize, Pose)> {
    w.targets().iter().enumerate().find_map(|(i, b)| {
        let q = b.pose;
        let hurt = bounds(b.hurt(), VolumeOrigin::new(q.x, q.y, q.z, 1));
        (b.hp > 0
            && b.mode != "immune"
            && (p.x - q.x).abs() <= 200.
            && (hurt[1]..=hurt[4]).contains(&p.y)
            && (hurt[2]..=hurt[5]).contains(&p.z))
        .then_some((i, q))
    })
}

fn freet(w: &World, t: &Track, out: &mut Vec<Command>) {
    let n = t.value("dragonAttack") as usize;
    // Breath and bite are direct attacks. The fireball owns a separate
    // collision even when it immediately intersects the practice bag.
    let Some(&due) = [2468., 3325., 4129.].get(n) else {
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
        if n == 1 {
            let dir = if q.x < p.x { -1 } else { 1 };
            let mut ball = Spawn::new(30565, "")
                .hide()
                .life(1000.)
                .at(
                    (q.x - t.pose.x) * f64::from(dir) - 26.,
                    q.y - t.pose.y,
                    60. - t.pose.z,
                )
                .strike(Strike::contact_only().area([-61., -25., -42., 102., 50., 84.]));
            ball.face = Some(dir * t.pose.dir);
            ball.velocity = [287., 0., 0.];
            out.push(ball.into());
        } else {
            out.push(Command::Targeted(i, Strike::contact_only()));
        }
    } else if n == 0 {
        return;
    }
    out.push(Command::Local("dragonAttack", (n + 1) as f64));
}

fn toggle_follow(w: &World, out: &mut Vec<Command>) {
    let enable = !w.has(FOLLOW);
    out.push(if enable {
        Command::Buff(FOLLOW, -1.)
    } else {
        Command::RemoveBuff(FOLLOW)
    });
    for unit in w
        .objects()
        .iter()
        .map(|o| &o.track)
        .filter(|u| u.stage.summon)
    {
        let p = w.actor().pose;
        let mut ops = vec![Command::Local(FOLLOW, f64::from(enable))];
        if enable {
            ops.push(Command::Local("followDX", unit.pose.x - p.x));
            ops.push(Command::Local("followDY", unit.pose.y - p.y));
        } else {
            ops.push(Command::Rebase);
        }
        out.push(Command::Object(unit.origin.entity, ops));
    }
}

pub(super) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    if t.skill() == 394
        && t.origin.entity == 0
        && s == Signal::Update
        && t.value("delarionSignal") != 0.
    {
        out.push(Command::Local("delarionSignal", 0.));
        for (i, b) in w.targets().iter().enumerate() {
            if b.hp <= 0 || b.mode == "immune" {
                continue;
            }
            // Use the observed room volume as the targeting envelope.
            // The invisible relay itself is registered at the caster.
            let q = b.pose;
            if (t.pose.x - q.x).abs() <= 1000.
                && (t.pose.y - q.y).abs() <= 450.
                && (t.pose.z - q.z).abs() <= 450.
            {
                let mut hit = Strike::contact_only();
                hit.direct = Some(i);
                out.push(Spawn::new(30582, "").hide().life(14.).strike(hit).into());
            }
        }
    }
    if t.skill() == 168 && t.object == Some(26418) {
        return sticky_throw::event(w, t, s, out);
    }
    if t.stage.name == "summonFollowCast" && s == Signal::Exit && t.elapsed >= t.limit {
        toggle_follow(w, out);
    }
    if t.stage.summon && s == Signal::Update {
        if t.value("dismissAt") > 0. {
            return dismiss::retire(w, t, out);
        }
        if t.value(FOLLOW) != 0. {
            // Keep the formation on the ground plane. Individual pathing
            // speeds are not available in the summon placement events.
            let p = formation(w, t);
            out.push(Command::Position([p.x, p.y, p.z]));
        }
        if t.skill() == 46 {
            dark_lunacy::recover(w, t, out);
        }
        if t.skill() == 311 && t.value("rageAt") > 0. {
            return rage::attack(w, t, out);
        }
        if t.skill() == 96 && t.value("eclipseAt") > 0. {
            return eclipse_fall::attack(w, t, out);
        }
        if w.has(wait::ORDER) {
            return wait::pending(w, t, out);
        }
        let n = t.value("spiritPulse") as u32;
        let due = match t.skill() {
            21 => 2158. + 1072. * f64::from(n / 2) + 54. * f64::from(n % 2),
            22 => return naias(w, t, out),
            23 => 2157. + 1057. * f64::from(n),
            24 => 2246. + 1059. * f64::from(n),
            25 => return hodor(w, t, out),
            44 => return sandor(w, t, out),
            45 => return aukuso::attack(w, t, out),
            46 => return louise::attack(w, t, out),
            47 => return echeverria(w, t, out),
            76 => return greater::murker(w, t, out),
            77 => return greater::glaerin(w, t, out),
            78 => return greater::aquarius(w, t, out),
            79 => return greater::flame_hulk(w, t, out),
            80 => return freet(w, t, out),
            96 => return ramos::attack(w, t, out),
            311 => return kuruta(w, t, out),
            _ => return,
        };
        if wait::elapsed(w, t) >= due {
            out.push(Command::Local("spiritPulse", f64::from(n + 1)));
            at_landing(w, t, out);
        }
    }
    if t.skill() == 45 && s == Signal::Update {
        aukuso::projectile(w, t, out);
    }
    if t.skill() == 46 && s == Signal::Update {
        louise::projectile(w, t, out);
    }
    if t.skill() == 76 && t.object == Some(30573) && s == Signal::Update {
        greater::swarm(w, t, out);
    }
    if matches!(
        (t.skill(), t.object),
        (78, Some(48012 | 30561 | 30574)) | (80, Some(30565))
    ) {
        // Linked members have no independent Cast to align the first
        // update with registration. Do not lose a tick at each generation.
        if s == Signal::Clock && t.frame < 0 {
            out.push(Command::ClockAt(w.now() - t.start));
        }
        if s == Signal::Update && matches!(t.object, Some(30574 | 30565)) && t.count > 0 {
            out.push(Command::Finish);
        }
    }
    if t.skill() == 77 && t.object == Some(30562) && t.strike().is_some() && s == Signal::Update {
        greater::lightning_box(t, out);
    }
    if t.skill() == 20
        && t.origin.entity == 0
        && let Signal::Contact(i) = s
    {
        if w.has(wait::ORDER) {
            out.push(Command::Set("whippedWhileWaiting", 1.));
        }
        let mut shade = Effect::new("character/mage/effect/animation/dominionpowerup/lv95posticusluna/dominionpowerupawakening_damage.ani").rate(1.);
        shade.target = Some(i);
        shade.life = Some(2500.);
        out.push(shade.into());
        for tick in 1..=5 {
            let bite = Spawn::new(30582, "")
                .hide()
                .life(10.)
                .strike(Strike::new("", "").pause(0.))
                .lock(i);
            out.push(Command::Schedule(
                w.now() + 500. * f64::from(tick),
                vec![bite.into()],
            ));
        }
    }
}
