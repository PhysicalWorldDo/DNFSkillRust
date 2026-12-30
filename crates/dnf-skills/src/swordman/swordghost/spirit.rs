use super::*;
pub(super) fn active(w: &World) -> Option<&Track> {
    let last = w
        .objects()
        .iter()
        .rev()
        .find(|o| o.track.stage.name == "spirit")?;
    let t = &last.track;
    if t.origin.entity as f64 == w.var("returned") || (t.origin.entity as f64) < w.var("lastSpirit")
    {
        return None;
    }
    let fade = if t.object == Some(26767) && t.value("stage") == 2. {
        t.frame_start(17)
    } else {
        t.motion
            .markers
            .iter()
            .find(|m| layers::exits(&m.tag))
            .map_or(t.limit, |m| t.frame_start(m.frame as usize))
    };
    (t.elapsed < fade).then_some(t)
}
pub(super) fn recall(w: &World, mut stage: Stage) -> Stage {
    if let Some(t) = active(w) {
        stage = stage.enter(Command::RemoveEntity(t.origin.entity));
    }
    stage
}
pub(super) fn plan(w: &World, r: Request) -> Result<Vec<Stage>, &'static str> {
    Ok(match r.key.id {
        284 => vec![Stage::new(209)],
        294 => vec![Stage::new(216)],
        298 => vec![Stage::new(253)],
        301 => vec![Stage::new(if r.variant == 0 { 251 } else { 252 })],
        287 => vec![Stage::new(208)],
        285 => {
            let t = active(w).ok_or("spirit")?;
            let target = t.origin.entity;
            vec![
                Stage::new(233)
                    .invincible()
                    .enter(Command::Set("returned", target as f64))
                    .enter(Command::Buff("retrace", row(record(r.key), r.level, 0)))
                    .enter(Command::Local("returnX", t.pose.x))
                    .enter(Command::Local("returnY", t.pose.y + t.value("depth"))),
                Stage::new(234).invincible(),
            ]
        }
        293 if r.variant == 2 => {
            // The fast ready frames and the detached attack share the same
            // update cadence, including the first tick after registration.
            let mut ready = Stage::new(399);
            ready.contact_interval = 4.;
            vec![ready]
        }
        293 if r.variant == 1 => vec![Stage::new(398).hit(212, "attack")],
        293 => vec![
            recall(w, Stage::new(246).hit(149, "attack")).enter(
                Spawn::new(26808, "")
                    .at(-60., -25., 0.)
                    .rate(rate(w, r.key)),
            ),
        ],
        _ => return Err("unimplemented"),
    })
}
pub(super) fn input(w: &World, key: &str) -> Option<InputAction> {
    let r = w.selection();
    let id = record(r.key)
        .controls()
        .demonstration(r.variant)
        .unwrap_or(r.key.id);
    if key == "linked" {
        let other = match id {
            301 if r.variant == 2 => 288,
            284 | 287 | 294 | 298 | 301 => 285,
            285 | 291 | 297 | 299 | 303 | 344 => 284,
            293 if r.variant == 1 => 283,
            293 => return Some(InputAction::Refuse("variant")),
            _ => return None,
        };
        return Some(InputAction::Cast(linked(w, other, None)?));
    }
    if (id, r.variant, key) == (301, 2, "A") {
        return Some(InputAction::Refuse("trigger"));
    }
    if key == "A"
        && separate(r)
        && w.active()
            .is_some_and(|a| is_sword(a) || learned(w, 300) > 0 && matches!(a.skill(), 174 | 169))
    {
        return Some(InputAction::Apply(vec![Command::Parallel(r, summon(w, r))]));
    }
    None
}
fn separate(r: Request) -> bool {
    matches!(r.key.id, 284 | 287 | 294 | 298)
        || r.key.id == 293 && r.variant == 2
        || r.key.id == 301 && r.variant != 2
}
pub(super) fn is_sword(t: &Track) -> bool {
    matches!(t.skill(), 5 | 282 | 288 | 292 | 295 | 302 | 304)
        || t.skill() == 293 && t.variant() == 1
}
pub(super) fn spirit(mut o: Spawn) -> Spawn {
    o.stage.name = "spirit".into();
    let depth = if o.offset[1] == -1. { 1. } else { 0. };
    o.on(When::Enter, Command::Local("depth", depth))
}
fn summon(w: &World, r: Request) -> Vec<Command> {
    let speed = rate(w, r.key);
    let data = |i| field(record(r.key), i);
    let obj = match r.key.id {
        294 | 298 | 301 => return wind::summon(w, r),
        284 => {
            let mut slash = Spawn::new(26767, "").at(data(0), -1., 0.).rate(speed);
            slash.stage.substep_while_idle = true;
            slash
        }
        287 => {
            let bonus = |i| {
                if learned(w, 336) > 0 {
                    field(record(r.key.profession().skill(336)), i) / 1000.
                } else {
                    0.
                }
            };
            let mut slash = Spawn::new(26762, "")
                .at(data(0), -1., 0.)
                .rate(speed * (1. + bonus(1)))
                .scale(1. + bonus(0));
            slash.stage.substep_while_idle = true;
            slash
        }
        293 => {
            let mut moon = Spawn::new(26808, "attack")
                .at(data(2) + 35., data(3) + 10., 0.)
                .motion(1)
                .scale(data(0) / 100. * 1.3)
                .rate(speed);
            moon.stage.substep_while_idle = true;
            moon.stage.contact_interval = 4.;
            if let Some(hit) = &mut moon.stage.strike {
                hit.pause = Some(70.);
            }
            moon
        }
        _ => return vec![],
    };
    vec![spirit(obj).into()]
}
pub(super) fn phase(w: &World, t: &Track, n: usize, rate: f64, out: &mut Vec<Command>) {
    if let Some(path) = w.library().object_motion(t.object.unwrap(), n) {
        out.extend([
            Command::Local("stage", n as f64),
            Command::ObjectMotion(path.to_string(), rate),
        ]);
    }
}
pub(super) fn strike(w: &World, t: &Track, slot: usize, key: &str) -> Strike {
    let path = w
        .library()
        .object_attack(t.object.unwrap(), slot)
        .unwrap_or_default();
    Strike::new(path, key)
}
fn rush(w: &World, t: &Track, out: &mut Vec<Command>) {
    let stage = t.value("stage") as usize;
    if stage == 2 {
        return;
    }
    // Travel includes the ready clip. In the empty-room trace the spirit
    // covers 450 px in 120 active ms, partway through the second attack loop.
    let u = ((t.active_ms - t.value("spawnStep")) / 120.).min(1.);
    let dx = field(record(t.request().key), 3) * t.pose.dir as f64;
    out.push(Command::Position([
        t.from.x + (dx * u * (2. - u)).round(),
        t.from.y,
        t.from.z,
    ]));
    if u >= 1. {
        out.push(Command::Rebase);
        phase(w, t, 2, 1.1, out);
    } else if t.elapsed >= t.limit {
        phase(w, t, 1, t.rate, out);
    }
}
pub(super) const SLASHES: [&str; 5] = [
    "StartFirstSlash",
    "StartSecondSlash",
    "StartThirdSlash",
    "StartLastSlash",
    "StartAddSlash",
];
fn quad(w: &World, t: &Track, out: &mut Vec<Command>) {
    let stage = t.value("stage") as usize;
    if stage < 2 && t.elapsed >= t.limit {
        phase(w, t, stage + 1, t.rate, out);
    }
    if stage == 2 && learned(w, 336) > 0 && marker(t, t.frame, "busyend").is_some() {
        phase(w, t, 3, t.rate, out);
    }
}
pub(super) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    match (t.object, s) {
        (None, Signal::Frame(f))
            if separate(t.request())
                && ["createvengeancespirit", "spiritslashvs"]
                    .iter()
                    .any(|n| marker(t, f, n).is_some()) =>
        {
            out.extend(summon(w, t.request()));
        }
        (None, Signal::Exit) if t.skill() == 285 && t.index == 0 => {
            let (x, y) = w
                .objects()
                .iter()
                .find(|o| o.track.origin.entity as f64 == w.var("returned"))
                .map_or((t.value("returnX"), t.value("returnY")), |o| {
                    (o.track.pose.x, o.track.pose.y + o.track.value("depth"))
                });
            out.push(Command::Position([x, y, 0.]));
        }
        (Some(_), Signal::Enter) if t.stage.name == "spirit" => {
            if t.object == Some(26767) {
                out.push(Command::Local("spawnStep", w.dt()));
                out.push(Command::Install(strike(w, t, 0, "attack")));
            }
            out.push(Command::Set("lastSpirit", t.origin.entity as f64))
        }
        (Some(26767), Signal::Update) => rush(w, t, out),
        (Some(26762), Signal::Update) => quad(w, t, out),
        (Some(26762), Signal::Frame(f)) => {
            if let Some(i) = SLASHES.iter().position(|name| marker(t, f, name).is_some()) {
                out.push(Command::Install(strike(
                    w,
                    t,
                    i,
                    &format!("attack{}", (i + 1).min(4)),
                )));
            }
        }
        _ => {}
    }
}
