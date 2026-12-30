//! The third awakening locks only its chosen predecessor. Control volumes
//! never deal direct damage. The final blast resolves as a separate object.
use super::*;
use crate::common::cost::cost;

pub(super) fn link(w: &World, opposite: bool) -> Request {
    let second = (w.selection().variant == 1) ^ opposite;
    linked(w, if second { 48 } else { 71 }, Some(0)).unwrap()
}
fn layers(group: usize) -> Vec<Effect> {
    let (dir, names) = match group {
        0 => ("start", "floorstart_04 backbgstart_black"),
        1 => (
            "ready",
            "floorready_06 frontdustready_00 backdustready_00 backbgready_black",
        ),
        2 => (
            "attack",
            "floorattack_00 backbgattack_black frontdustattack_05 frontstoneattack_06 backdustattack_13 backblastattack_00",
        ),
        _ => (
            "attack",
            "frontdustattackhit_08 frontblastattackhit_32 frontstoneattackhit_02 backblastattackhit_03 backdustattackhit_13 frontbgeffectattack_02",
        ),
    };
    names
        .split_whitespace()
        .map(|name| {
            let d = if name.starts_with("backbg") {
                -5
            } else if name.starts_with("floor") {
                -3
            } else if name.starts_with("back") {
                -1
            } else {
                2
            };
            Effect::new(format!(
                "character/fighter/effect/animation/finalheaven/{dir}/{name}.ani"
            ))
            .rate(1.)
            .depth(d)
        })
        .collect()
}
fn control(id: u32) -> Strike {
    let mut s = Strike::new(id, "");
    s.sound = Some(String::new());
    s
}
pub(super) fn plan(w: &World, r: Request) -> Result<Vec<Stage>, &'static str> {
    if r.key.id == 48 {
        let rate = if w.selection().key.id != 48 {
            1.
        } else {
            speed(w, 0.)
        };
        let mut stages=vec![Stage::new(195).named("cry").on(When::Marker("dust start"),Effect::new("passiveobject/character/fighter/animation/finalheaven/backduststart_02.ani").depth(-2).rate(1.))
            .on(When::Marker("dust start"),Spawn::new(26573,"").at(0.,-1.,0.).strike(Strike::new("","").pause(0.))),
            Stage::new(196).named("draw").strike(control(111)),
            Stage::new(197).named("fist").strike(control(109)).on(When::Marker("muscle ready"),Command::Local("cancelReady",1.))];
        for (i, a) in stages.iter_mut().enumerate() {
            a.armor = true;
            a.rate = Some(rate);
            a.cues
                .extend(layers(i).into_iter().map(|e| (When::Enter, e.into())));
        }
        return Ok(stages);
    }
    let choice = link(w, false);
    if w.cooldown(choice.key.id) > 0. {
        return Err("cooldown");
    }
    let mut stages = vec![];
    for (i, names) in [
        "abottom_00 abackground_00 acover_00",
        "bcover_00 bbottom_00 bbackground_00",
        "cbackground_00 ccover_24",
    ]
    .iter()
    .enumerate()
    {
        let mut a = Stage::new(274 + i)
            .rate(1.)
            .armor()
            .named(["call", "barrage", "descent"][i]);
        if i == 0 {
            a = a.enter(Command::Cooldown(choice.key.id, cost(w, choice).cooldown));
        }
        for name in names.split_whitespace() {
            let depth = if name.contains("cover") {
                2
            } else if name.contains("background") {
                -4
            } else {
                -2
            };
            let mut layer = Effect::new(format!(
                "character/fighter/effect/animation/blowtodestruction/blowtodestructionpart{name}.ani"
            ))
            .depth(depth)
            .rate(1.);
            if i == 0 {
                // The opening group spans the screen with a fixed world X offset.
                layer =
                    layer
                        .draw_scale(1067. / 850., 1.)
                        .at(-10. * w.actor().pose.dir as f64, 0., 0.);
            } else if i == 2 {
                layer = layer.at(0., 0., -3000.);
            }
            a = a.enter(layer);
        }
        stages.push(a);
    }
    Ok(stages)
}
fn release(w: &World, out: &mut Vec<Command>) {
    for (i, t) in w.targets().iter().enumerate() {
        if t.statuses.contains_key("overpower") {
            out.push(Command::Release(i));
        }
    }
}
fn gather(w: &World, t: &Track, out: &mut Vec<Command>) {
    let m = record(t.request().key);
    let second = t.skill() == 48;
    let vx = field(m, if second { 4 } else { 0 }) * w.dt() / 1000.;
    let vy = if second {
        field(m, 5) * w.dt() / 1000.
    } else {
        vx
    };
    let aim = t.pose.x
        + if second {
            t.pose.dir as f64 * field(m, 0)
        } else {
            0.
        };
    for (i, target) in w.targets().iter().enumerate() {
        if target.fixed || !target.statuses.contains_key("overpower") {
            continue;
        }
        let p = target.pose;
        out.push(Command::PullTarget(
            i,
            [
                p.x + (aim - p.x).clamp(-vx, vx),
                p.y + (t.pose.y - p.y).clamp(-vy, vy),
                p.z,
            ],
        ));
    }
}
fn heaven(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    match s {
        Signal::Contact(i) if t.object == Some(26573) || t.stage.name == "draw" => {
            out.push(Command::Status(i, "overpower", 3000.))
        }
        Signal::Contact(_) if t.stage.name == "fist" => out.push(Command::Local("confirmed", 1.)),
        Signal::Clock if t.stage.name == "draw" => gather(w, t, out),
        Signal::Frame(f) if t.marker(f, "exp start").is_some() => {
            let hit = t.value("confirmed") > 0.;
            out.push(Command::Close);
            if hit {
                out.extend(layers(3).into_iter().map(Command::from));
            }
            out.push(
                Spawn::new(if hit { 26574 } else { 26576 }, "")
                    .strike(Strike::new("", if hit { 1 } else { 2 }).pause(if hit {
                        500.
                    } else {
                        0.
                    }))
                    .at(0., -1., 0.)
                    .delay(w.dt())
                    .into(),
            );
        }
        Signal::Frame(f) if t.marker(f, "release hold").is_some() => release(w, out),
        Signal::Exit if t.stage.name == "fist" => release(w, out),
        Signal::Interrupt => release(w, out),
        _ => {}
    }
}
pub(super) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    if t.skill() == 48 {
        return heaven(w, t, s, out);
    }
    if t.object.is_some() {
        if let Signal::Contact(i) = s
            && t.strike().is_some_and(|s| s.key != "attack5")
            && w.active().is_some_and(|a| a.origin.cast == t.origin.cast)
        {
            out.push(Command::Status(i, "overpower", 5000.));
        }
        return;
    }
    match s {
        Signal::Enter if t.index == 0 => out.push(Command::Local("facing", t.pose.dir as f64)),
        Signal::Frame(f) => {
            for m in t.motion.markers.iter().filter(|m| m.frame == f) {
                let i = match m.tag.as_str() {
                    "attack try" => 0,
                    "attack 1" => 1,
                    "attack 2" => 2,
                    "attack 3" => 3,
                    "attack 4" => 4,
                    _ => continue,
                };
                if i == 4 {
                    release(w, out)
                }
                let id = if i == 0 { 109082710 } else { 109082711 };
                let mut wave = Spawn::new(id, i + 1).at(0., 0., -t.pose.z);
                if i > 1
                    && let Some(slot) = w.library().object_attack(id, i - 1)
                {
                    wave = wave.strike(Strike::new(slot, i + 1).pause(0.));
                }
                out.push(wave.into());
            }
        }
        Signal::Update if t.index > 0 => gather(w, t, out),
        Signal::Exit if t.index == 0 => {
            let distance = |p: dnf_sim::Pose| (p.x - t.pose.x).hypot(p.y - t.pose.y);
            if let Some(target) = w
                .targets()
                .iter()
                .filter(|a| a.hp > 0 && a.statuses.contains_key("overpower"))
                .max_by(|a, b| {
                    a.start_hp
                        .cmp(&b.start_hp)
                        .then_with(|| distance(b.pose).total_cmp(&distance(a.pose)))
                })
            {
                out.push(Command::Position([target.pose.x, target.pose.y, 0.]));
            }
        }
        Signal::Exit if t.index == 1 => {
            out.extend([Command::Move([0., 0., 3000.]), Command::Face(1)])
        }
        Signal::Exit | Signal::Interrupt => {
            out.push(Command::Face(t.value("facing") as i32));
            release(w, out);
        }
        _ => {}
    }
}
