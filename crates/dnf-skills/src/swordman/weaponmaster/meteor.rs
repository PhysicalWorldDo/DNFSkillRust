use super::*;
use dnf_sim::{
    Pose,
    world::{edge, lane},
};

// 7142 polls the 50 ms controller from short updates. In ordinary playback
// schedule against the start of the volley, keeping the observed mean poll
// delay without rounding every blade up to another 19.5 ms step.
const POLL_DELAY: f64 = 1.75;
const TRACKING_POLL_DELAY: f64 = 3.;
const AIR_WAIT: f64 = 500.;
const DESCENT: f64 = 150.;

fn blade_due(w: &World, t: &Track, ms: f64, n: f64, interval: f64, poll: f64) -> bool {
    let deadline = if w.custom_steps() && n > 0. {
        t.value("last") + interval
    } else {
        interval + n * (interval + poll)
    };
    ms + 1e-8 >= deadline
}

const BLADE_SHAKE: Command = Command::Shake {
    power: 2.,
    duration: 80.,
};

pub(super) fn plan(w: &World, r: Request) -> Vec<Stage> {
    let m = record(r.key);
    let v = |i| row(m, r.level, i);
    let vp = r.variant == 1;
    if r.variant == 2 {
        return vec![summon()];
    }
    let p = w.actor().pose;
    // VP1 halves timer 972 (aim), keeping both 500 ms waits intact.
    let aim = v(2) * if vp { 0.5 } else { 1. };
    let gap = v(5) + POLL_DELAY;
    let tail = AIR_WAIT + DESCENT;
    let rain = Stage::new(146)
        .manual_media()
        .ms(v(4) * gap + tail)
        .enter(Command::Local("x", p.x))
        .enter(Command::Local("y", p.y))
        .enter(Command::Local("rainDuration", v(4) * v(5)))
        .enter(Command::Local("gap", gap))
        .enter(Command::Local("tail", tail));
    let mut rise = Stage::new(145)
        .manual_media()
        .ms(aim + AIR_WAIT)
        .enter(Command::Shake {
            power: 3.,
            duration: 200.,
        })
        .enter(
            Spawn::new(25524, "")
                .strike(Strike::new("", 1))
                .path("up_meteorsword_shock1")
                .at(0., 0., 1.),
        );
    rise.invincible = vp;
    let mut land = Stage::new(147)
        .manual_media()
        .strike(Strike::new(89, 3))
        .arc(0., 0.)
        .enter(Effect::new("exp_meteorsword_exp_main").rate(1.).depth(2))
        .enter(Effect::new("exp_meteorsword_exp_floor").rate(1.).depth(-3));
    if vp {
        land = land.invincible().exit(Command::Buff("landing", 1000.));
    }
    vec![
        Stage::new(142).manual_media().rate(1.).whole(),
        rise,
        rain.enter(Command::Hide),
        land,
    ]
}

fn thunder(w: &World, t: &Track, aim: Pose, out: &mut Vec<Command>) {
    let n = t.value("thunder");
    if learned(w, 239) == 0 || n >= 3. {
        return;
    }
    out.push(Command::Local("thunder", n + 1.));
    let sword = weapon_index(w);
    let scale = if t.variant() == 1 { 1.55 } else { 1. };
    out.push(
        Spawn::new(25949, 4)
            .path(format!("bigswordboom{sword}_sword"))
            .from(aim)
            .scale(scale)
            .into(),
    );
    shockwave(sword, aim, scale, 90., out);
}

fn weapon_index(w: &World) -> usize {
    match w.actor().weapon.as_str() {
        "short" => 1,
        "katana" => 2,
        "blunt" => 3,
        "heavy" => 4,
        _ => 5,
    }
}

fn shockwave(sword: usize, aim: Pose, scale: f64, delay: f64, out: &mut Vec<Command>) {
    if sword == 5 || sword == 3 {
        let (id, k, art) = if sword == 5 {
            (25951, 5, "lightswordshockwave")
        } else {
            (25950, 9, "damage-back")
        };
        let mut wave = Spawn::new(id, k);
        if sword == 5 {
            wave = wave.strike(Strike::new("", k));
        }
        out.push(wave.path(art).from(aim).scale(scale).delay(delay).into());
    }
}

fn scatter(w: &World, aim: &mut Pose, range: f64) -> f64 {
    let [kind, angle, radius, facing] = w.effect_samples();
    let angle = angle * std::f64::consts::TAU;
    let radius = radius.sqrt() * range;
    aim.x += (angle.cos() * radius).trunc();
    aim.y += (angle.sin() * radius * 0.29).trunc();
    aim.dir = if facing < 0.5 { 1 } else { -1 };
    kind
}

const VP_DIR: &str = "passiveobject/character/swordman/animation/meteorsword/vpoption/";
const RAIN: &str = "meteorRain";
const SKY_SWORD: u32 = 109128341;
const METEOR: u32 = 109128377;

// The eight pairs are separate draws at fixed offsets from the caster. The
// light columns keep playing at their original positions after recovery.
fn summon() -> Stage {
    let mut body = Stage::new(382).manual_media().whole().rate(1.188);
    for (kind, x, y) in [
        ('h', -70., -30.),
        ('c', -30., -20.),
        ('d', 30., -10.),
        ('a', -100., 20.),
        ('g', 10., 20.),
        ('b', -50., 30.),
        ('f', -80., 40.),
        ('e', 20., 50.),
    ] {
        let layer = |path| {
            Effect::new(path)
                .rate(1.)
                .at(x, y, 80.)
                .depth(if y < 0. { -1 } else { 1 })
        };
        body = body
            .enter(layer(format!("{VP_DIR}meteorswordcpreadysword{kind}_00.ani")).attach())
            .enter(layer("meteorswordcpeffect_00".to_owned()));
    }
    body
}

fn strongest(w: &World) -> Option<usize> {
    w.targets()
        .iter()
        .enumerate()
        .filter(|(_, t)| t.hp > 0 && t.mode != "immune")
        .min_by_key(|(_, t)| -t.hp)
        .map(|(i, _)| i)
}

// Once released the rain has its own clock. Keep the original cast time
// and facing even if the player moves or starts another skill.
fn launch(w: &World, t: &Track, out: &mut Vec<Command>) {
    let r = t.request();
    let m = record(r.key);
    let (count, period) = if learned(w, 239) > 0 {
        crate::common::group::multi(w, r, "attack4")
    } else {
        (0, 1000.)
    };
    // Keep the room lighting through the last sword's landing and flash.
    let duration = 1000. + (row(m, r.level, 4) + 1.) * (row(m, r.level, 5) + w.dt());
    out.push(
        Stage::timer(RAIN, duration.max(count as f64 * period + 650.) - t.elapsed)
            .enter(Command::Local("released", t.elapsed))
            .enter(Command::Local(
                "target",
                strongest(w).map_or(0., |i| (i + 1) as f64),
            ))
            .enter(Command::Local("strikes", count as f64))
            .enter(Command::Local("period", period))
            .timeline(),
    );
}

fn rain(w: &World, t: &Track, out: &mut Vec<Command>) {
    let elapsed = t.value("released") + t.elapsed;
    if elapsed < 1000. {
        return;
    }
    let r = t.request();
    let m = record(r.key);
    let target = (t.value("target") as usize)
        .checked_sub(1)
        .and_then(|i| w.targets().get(i))
        .filter(|a| a.hp > 0 && a.mode != "immune");
    let (x, y) = target.map_or_else(
        || (edge(t.from.x + 180. * t.from.dir as f64), t.from.y),
        |a| (a.pose.x, a.pose.y),
    );
    let mut aim = Pose {
        x,
        y,
        z: 0.,
        dir: 1,
    };
    let n = t.value("thunder");
    let count = t.value("strikes");
    if n < count && elapsed >= (n + 1.) * t.value("period") {
        let sword = weapon_index(w);
        let mut sky = Spawn::new(SKY_SWORD, "")
            .motion(sword)
            .from(aim)
            .at(0., 0., 1000.)
            .on(When::Enter, Command::Local("sword", sword as f64))
            .on(
                When::Enter,
                Command::Local("final", if n + 1. == count { 1. } else { 0. }),
            );
        sky.stage.substep_while_idle = true;
        out.extend([Command::Local("thunder", n + 1.), sky.into()]);
    }
    let blades = t.value("blades");
    let total = row(m, r.level, 4);
    let ms = elapsed - 1000.;
    if blades < total && blade_due(w, t, ms, blades, row(m, r.level, 5), TRACKING_POLL_DELAY) {
        let kind = scatter(w, &mut aim, field(m, 1));
        let mut blade = Spawn::new(METEOR, 2)
            .motion(1 + (kind * 8.) as usize)
            .from(aim)
            .map_hit(|hit| hit.pause(50.))
            .on(
                When::Marker("CreateAttackEffect"),
                Effect::new("meteorswordvpattackfront_00").depth(2),
            )
            .on(
                When::Marker("CreateAttackEffect"),
                Effect::new("meteorswordvpattackbottom_00").depth(-3),
            );
        blade.stage.substep_while_idle = true;
        out.extend([
            Command::ConsumeSamples(4),
            BLADE_SHAKE,
            blade.into(),
            Command::Local("blades", blades + 1.),
            Command::Local("last", ms),
        ]);
    }
    if blades >= total && n >= count && elapsed >= count * t.value("period") + 650. {
        out.push(Command::Finish);
    }
}

fn descend(w: &World, t: &Track, out: &mut Vec<Command>) {
    // The first sword is registered on an idle step, before the objects
    // enable short updates. Sample the previous pose from registration,
    // including the interval before the object's first update.
    let u = ((w.now() - w.dt() - t.start) / 300.).clamp(0., 1.);
    out.push(Command::Position([
        t.from.x,
        t.from.y,
        (t.from.z * (1. - u * u)).round(),
    ]));
    if u < 1. {
        out.push(Command::LoopClip);
        return;
    }
    let sword = t.value("sword") as usize;
    let attack = w.library().object_attack(SKY_SWORD, 0).unwrap_or("");
    out.extend([
        Command::Rebase,
        Command::ObjectMotion(format!("bigswordboom{sword}_sword"), 1.),
        Command::Install(Strike::new(attack, 4).pause(50.)),
        Effect::new("bigswordboom_01").depth(1).into(),
    ]);
    shockwave(sword, Pose { z: 0., ..t.from }, 1., 0., out);
    if t.value("final") > 0. {
        for (side, depth) in [("front", 2), ("bottom", -3)] {
            out.push(
                Effect::new(format!("{VP_DIR}meteorswordvpattackfinish{side}_00.ani"))
                    .depth(depth)
                    .into(),
            );
        }
    }
}

fn tracking_shock(w: &World, t: &Track, i: usize, out: &mut Vec<Command>) {
    let target = &w.targets()[i];
    if target.hp <= 0 || target.control_immune || learned(w, 239) == 0 {
        return;
    }
    let Some(owner) = crate::registry::linked(w, 239, Some(0)) else {
        return;
    };
    let passive = record(owner.key);
    let chance = row(passive, owner.level, 30) / 100.;
    let life = row(passive, owner.level, 32);
    // Group 15 redirects attack6 to 239/attack3. The 30582 writes have
    // no collision. Later sky swords refresh the same train on that target.
    // Two 11 s captures averaged 502.44 and 501.84 ms between requests.
    out.extend([
        Command::Owner(owner),
        Command::Chance(
            chance,
            vec![
                Command::Status(i, "shock", life),
                Command::Periodic {
                    target: i,
                    key: "attack3",
                    interval: 502.,
                    delay: Some(0.),
                    duration: life,
                },
            ],
        ),
        Command::Owner(t.request()),
    ]);
}

pub(super) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    let r = t.request();
    let vp = t.variant() == 1;
    if t.object == Some(SKY_SWORD) && s == Signal::Update && t.strike().is_none() {
        descend(w, t, out);
        return;
    }
    if t.object.is_some() {
        if let Signal::Contact(i) = s
            && let Some(hit) = t.strike()
        {
            if hit.key == "attack1" && vp {
                out.push(Command::Status(i, "overpower", 1500.));
            }
            if hit.key == "attack4" {
                if t.object == Some(SKY_SWORD) && t.value("sword") == 5. {
                    tracking_shock(w, t, i, out);
                    return;
                }
                let name = match w.actor().weapon.as_str() {
                    "short" => "immobile",
                    "katana" => "wound",
                    "heavy" => "overpower",
                    "blunt" => "stun",
                    _ => "shock",
                };
                out.push(Command::Status(i, name, if vp { 3200. } else { 2000. }));
            }
        }
        return;
    }
    if r.variant == 2 {
        match (t.stage.name.as_str(), s) {
            (RAIN, Signal::Update) => rain(w, t, out),
            (_, Signal::Frame(11)) => launch(w, t, out),
            _ => {}
        }
        return;
    }
    let m = record(r.key);
    let v = |i| row(m, r.level, i);
    let height = field(m, 12);
    let mut aim = Pose {
        x: t.value("x"),
        y: t.value("y"),
        z: 0.,
        dir: t.from.dir,
    };
    let n = t.value("blades");
    match (t.stage.motion.as_str(), s) {
        ("145", Signal::Travel) => {
            let u = (1. - t.elapsed / 200.).max(0.);
            if u == 0. {
                out.push(Command::Hide);
            }
            out.push(Command::Position([
                t.pose.x,
                t.pose.y,
                (height * (1. - u * u)).round(),
            ]));
        }
        ("146", Signal::Travel) => {
            let u = if n < v(4) {
                0.
            } else {
                (1. - (t.limit - t.elapsed) / DESCENT).clamp(0., 1.)
            };
            if u > 0. {
                out.push(Command::Show);
            }
            out.push(Command::Position([
                t.pose.x,
                t.pose.y,
                (height * (1. - u * u)).round(),
            ]));
        }
        ("146", Signal::Button("X")) => thunder(w, t, aim, out),
        ("146", Signal::Update) => {
            aim.x = edge(aim.x + w.dt() * 0.32 * w.x_axis() as f64);
            aim.y = lane(aim.y + w.dt() * 0.18 * w.y_axis() as f64);
            out.extend([Command::Local("x", aim.x), Command::Local("y", aim.y)]);
            if t.value("cursor") == 0. && (w.x_axis() != 0 || w.y_axis() != 0) {
                out.push(Command::Local("cursor", 1.));
                out.push(
                    Effect::new("shoot_meteorsword_targeting")
                        .at(
                            (aim.x - t.pose.x) * t.pose.dir as f64,
                            aim.y - t.pose.y,
                            -t.pose.z,
                        )
                        .depth(-1)
                        .rate(1.)
                        .into(),
                );
            }
            if n < v(4) && blade_due(w, t, t.elapsed, n, v(5), POLL_DELAY) {
                let kind = scatter(w, &mut aim, field(m, 1));
                let id = 1 + (kind * 6.) as u32;
                aim.z = 1.;
                out.extend([
                    Command::ConsumeSamples(4),
                    BLADE_SHAKE,
                    Spawn::new(25620 + id, "")
                        .strike(Strike::new("", 2))
                        .path(format!("dropsword{id}_meteorsword_swords"))
                        .from(aim)
                        .scale(if vp { 1.55 } else { 1. })
                        .into(),
                    Command::Local("blades", n + 1.),
                    Command::Local("last", t.elapsed),
                    Command::Limit(t.elapsed + (v(4) - n - 1.) * t.value("gap") + t.value("tail")),
                ]);
                if n + 1. == v(4) {
                    out.push(Command::Local("finalDrop", t.elapsed));
                }
            }
        }
        ("147", Signal::Clock) => out.push(Command::Shake {
            power: 5.,
            duration: 200.,
        }),
        _ => {}
    }
}
