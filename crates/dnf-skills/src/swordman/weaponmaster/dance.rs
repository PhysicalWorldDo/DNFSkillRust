//! Illusion Sword Dance. The melee blades, delayed silhouettes and wave
//! are separate actors, so releasing the player never truncates a shadow.
use super::*;
use crate::common::group::{multi, select};

struct Dance {
    slashes: u32,
    shadows: u32,
    quick: bool,
    paired: bool,
    light_shadows: bool,
    scale: f64,
    rate: f64,
    sword: &'static str,
}
const BLADES: [u32; 8] = [1, 3, 2, 4, 3, 1, 4, 2];

fn casting(w: &World, t: &Track) -> bool {
    w.active().is_some_and(|a| a.origin.cast == t.origin.cast)
}

impl Dance {
    fn light_pair(&self) -> bool {
        self.paired && self.sword == "beamswd"
    }

    fn new(w: &World, r: Request) -> Self {
        let quick = matches!(w.actor().weapon.as_str(), "light" | "katana") && mastery(w) >= 7;
        let n = multi(w, r, "attack1").0;
        let sword = match w.actor().weapon.as_str() {
            "heavy" => "lswd",
            "short" => "sswd",
            "katana" => "katana",
            "blunt" => "club",
            _ => "beamswd",
        };
        let light_shadows = quick && sword == "beamswd" && learned(w, 239) > 0;
        let speed = rate(w, r.key);
        Self {
            slashes: if quick { n } else { n.min(12) },
            shadows: if learned(w, 239) > 0 {
                multi(w, r, "attack1_sol").0
            } else {
                0
            },
            quick,
            paired: quick && r.variant == 1 || light_shadows && r.variant == 0,
            light_shadows,
            scale: if r.variant == 1 { 1.55 } else { 1. },
            rate: if light_shadows && r.variant == 2 {
                (speed * 2600.).trunc() / 1000.
            } else {
                (speed * 3787. / 1.629).round() / 1000.
            },
            sword,
        }
    }

    fn shadow(&self, t: &Track, index: u32, delay: f64) -> Command {
        if t.variant() == 1 || self.light_shadows {
            let clip = if t.variant() == 1 {
                let tag = ["a", "a", "b", "c"][index as usize];
                format!("illusionslashvpattack{tag}_01")
            } else {
                let pose = [2, 2, 3, 4][index as usize];
                format!("state_of_limit_illusion_{pose}")
            };
            let mut body = Spawn::new(109050167, "")
                .path(clip)
                .from(t.pose)
                .at(0., -1., 0.)
                .depth(-1)
                .scale(self.scale)
                .on(When::Enter, Command::Local("group", index as f64))
                .on(When::Enter, Command::Local("rate", self.rate));
            if t.variant() == 1 && self.light_shadows {
                // The VP1 silhouette can touch a target with its own ANI
                // boxes. Only its separate wind slashes carry damage.
                body = body.strike(Strike::contact_only()).frame_boxes();
            }
            if !self.light_pair() && !self.light_shadows {
                body = body.next_update();
                if index == 0 {
                    body.delay = 0.000001;
                }
            }
            body.stage.previous_interval = true;
            return body.into();
        }
        let lead = match index {
            3 => 270.,
            1 => 74.,
            _ => 110.,
        };
        Spawn::new(25535, "attack1_sol")
            .path(wind_name(index % 3))
            .at(0., -1., 0.)
            .delay(delay + lead)
            .rate(self.rate)
            .speed(200.)
            .map_hit(|s| s.pause(40.))
            .into()
    }

    fn swing(&self, w: &World, t: &Track, i: u32, delay: f64, out: &mut Vec<Command>) {
        let r = t.request();
        let remote = r.variant == 2;
        let autonomous = remote && self.light_shadows;
        if i > 0 || remote {
            let k = BLADES[((i + u32::from(remote && !autonomous)) % 8) as usize];
            let delta = if self.paired || autonomous {
                0.
            } else if remote {
                delay + 35.
            } else {
                t.value("step") - w.dt()
            };
            let mut o = Spawn::new(20032 + k, 1)
                .path(format!("illusionslashmelee{k}"))
                .from(t.pose)
                .at(0., 1., 1.)
                .scale(self.scale)
                .delay(delta)
                .rate(if autonomous && !casting(w, t) {
                    1.
                } else {
                    self.rate
                })
                .speed(200.)
                .map_hit(|s| s.pause(40.));
            if self.paired || autonomous {
                if !self.light_pair() && !autonomous {
                    o = o.next_update();
                }
                o.stage.previous_interval = true;
            }
            out.push(o.into());
        }
        if remote && !autonomous {
            out.push(
                Spawn::new(109128303, "")
                    .path(format!("illusionslash0{}vp2{}_00", 1 + i % 4, self.sword))
                    .delay(delay)
                    .rate(4.)
                    .depth(2)
                    .into(),
            );
        }
        if self.shadows > 0 {
            let n = self.slashes;
            let last = if r.variant == 1 || self.light_shadows {
                n
            } else {
                n - 1
            };
            if let Some(index) = [0, n / 3, 2 * n / 3, last].iter().position(|x| *x == i)
                && (index < self.shadows as usize || r.variant == 1)
            {
                out.push(self.shadow(t, index as u32, delay));
            }
        }
        if !remote
            && i % 2 == 0
            && let Some(wav) = w.weapon_cue(r.key, usize::from(i % 4 == 0))
        {
            out.push(voice(wav));
        }
    }

    fn end(&self, w: &World, t: &Track, delay: f64, out: &mut Vec<Command>) {
        let r = t.request();
        let blunt = self.sword == "club" && mastery(w) >= 7;
        let linked = !blunt && (r.variant == 1 || self.light_shadows) && self.shadows > 0;
        if r.variant == 2 && !self.light_shadows {
            out.push(
                Spawn::new(109128303, "")
                    .path(format!("illusionslashfinalvp2{}_00", self.sword))
                    .depth(2)
                    .delay(delay)
                    .into(),
            );
        }
        if !blunt {
            if !linked {
                out.push(
                    Spawn::new(20037, "")
                        .path("illusionslashwavebottom1")
                        .delay(delay)
                        .depth(-1)
                        .x(74.)
                        .speed(250.)
                        .scale(self.scale)
                        .into(),
                );
            }
            let wav = voice("HOANYOUNG_WAVE");
            out.push(if delay == 0. {
                wav
            } else {
                Command::Schedule(w.now() + delay, vec![wav])
            });
        }
        for shadow in [false, true] {
            if shadow && self.shadows == 0 {
                continue;
            }
            let wide = self.sword == "sswd" && mastery(w) >= 7;
            let key = match (blunt, shadow, wide) {
                (true, true, _) => "attack6_sol",
                (true, _, _) => "attack6",
                (_, true, _) => "attack2_sol",
                (_, _, true) => "attack5",
                _ => "attack2",
            };
            if select(w, record(r.key), r.variant).is_some_and(|g| g["weights"][key].is_null()) {
                continue;
            }
            let n = multi(w, r, key).0;
            let vy = w.y_axis() as f64 * 90.;
            if linked {
                let interval = multi(w, r, "attack2").1;
                let mut o = Spawn::new(20037, key)
                    .path("state_of_limit_illusion_wave_shadow")
                    .from(t.pose)
                    .x(65.)
                    .speed(if wide { 220. } else { 500. })
                    .scale(self.scale)
                    .life(n as f64 * interval)
                    .pulses(n, interval)
                    .frame_boxes()
                    .map_hit(|s| s.pause(40.))
                    .on(When::Enter, Command::Local("step", w.base_step()))
                    .on(When::Enter, Command::Local("initial", w.dt()));
                if !self.light_pair() && !self.light_shadows {
                    o = o.next_update();
                }
                o.stage.previous_interval = true;
                o.stage.contact_on_register = true;
                o.stage.substep_while_idle = self.light_pair() || self.light_shadows;
                o.velocity[1] = vy;
                out.push(o.into());
                out.push(Effect::new("illusionslashwavebottom1").into());
                return;
            }
            let interval = if r.variant == 1 { 305. } else { 250. };
            let (id, path) = if blunt {
                (20147, "1_shockwave_dodge")
            } else if shadow {
                (30582, "state_of_limit_illusion_wave_shadow")
            } else {
                (20037, "illusionslashwave")
            };
            let mut o = Spawn::new(id, key)
                .path(path)
                .delay(delay + if shadow { 40. } else { 0. })
                .scale(self.scale)
                .x(if blunt { 140. } else { 74. })
                .speed(if blunt { 0. } else { 220. })
                .life(n as f64 * interval)
                .pulses(n, interval)
                .frame_boxes();
            o.velocity[1] = vy;
            out.push(o.into());
        }
    }
}
fn wind_name(index: u32) -> String {
    format!("state_of_limit_illusion_wind_meele_0{index}")
}

pub(super) fn plan(w: &World, r: Request) -> Vec<Stage> {
    let d = Dance::new(w, r);
    if r.variant == 2 {
        let mut cast = Stage::new(412)
            .manual_media()
            .enter(voice("R_SM_VO_SWORD_DANCE_VP2_01"))
            .frame(2, voice("R_SM_VO_SWORD_DANCE_VP2_02"));
        if d.light_shadows {
            cast = cast.rate(d.rate).armor();
        }
        return vec![cast];
    }
    let guard = if r.variant == 1 { 0.9 } else { 0. };
    let mut seq = vec![];
    for i in 0..d.slashes {
        let slot = 51 + BLADES[i as usize % 8];
        let ms = if d.quick { 39. } else { 78. } * 1.629 / rate(w, r.key);
        let mut a = Stage::new(slot).armor().manual_media().rate(d.rate).ms(ms);
        a.guard = guard;
        if d.paired {
            if !d.light_pair() {
                a = a.whole();
            }
            if i == 0 {
                a.start_frame = 1;
            }
        }
        if i == 0 {
            a = a.enter(voice("SM_HOANYOUNG_START"));
        } else if i % 8 == 0 {
            a = a.enter(voice("R_SM_HOANYOUNG"));
        }
        seq.push(a);
    }
    let mut end = Stage::new(56)
        .manual_media()
        .armor()
        .rate(d.rate)
        .strike(Strike::new(46, 1).pause(40.))
        .enter(voice("SM_HOANYOUNG_FIN"))
        .frame(2, Effect::new("upper").attach());
    end.guard = guard;
    if d.paired {
        end.contact_on_pose = true;
        if let Some(wav) = w.weapon_cue(r.key, d.slashes as usize % 2) {
            end = end.enter(Command::Swung).frame(2, voice(wav));
        }
    }
    seq.push(end);
    seq
}

pub(super) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    if let Some(id) = t.object {
        return object(w, t, id, s, out);
    }
    let r = t.request();
    match (t.stage.motion.as_str(), s) {
        ("412", Signal::Enter) => {
            let d = Dance::new(w, r);
            if d.light_shadows {
                return;
            }
            for i in 0..d.slashes {
                d.swing(w, t, i, i as f64 * 36., out);
            }
            d.end(w, t, d.slashes as f64 * 36., out);
        }
        ("412", Signal::Frame(f)) if t.marker(f, "CreateMirage").is_some() => {
            let d = Dance::new(w, r);
            if d.light_shadows {
                // One sword owns all 24 poses. Its clock outlives the actor.
                let mut sword = Spawn::new(109128303, "")
                    .path("illusionslash01vp2beamswd_00")
                    .from(t.pose)
                    .rate(rate(w, r.key) * 2.6)
                    .depth(2);
                sword.stage.substep_while_idle = true;
                out.push(sword.into());
            }
        }
        ("412", _) => {}
        ("56", Signal::Enter) => {
            if t.stage.contact_on_pose && w.actor().weapon != "light" {
                out.push(Command::Interval(t.frame_start(4)));
            } else if (t.variant() == 1 || t.stage.contact_on_pose) && learned(w, 239) > 0 {
                out.push(Dance::new(w, r).shadow(t, 3, 0.));
            }
        }
        ("56", Signal::Clock) if t.stage.contact_on_pose => {
            if t.elapsed == 0. && learned(w, 239) > 0 && w.actor().weapon != "light" {
                out.push(Dance::new(w, r).shadow(t, 3, 0.));
            }
            if t.frame >= 6 && t.value("sent") == 0. {
                out.push(Command::Local("sent", 1.));
                Dance::new(w, r).end(w, t, 0., out);
            }
        }
        ("56", Signal::Frame(6)) => {
            if !t.stage.contact_on_pose {
                Dance::new(w, r).end(w, t, 0., out);
            }
            out.push(Effect::new("smash").attach().depth(2).into());
            out.push(voice("HOANYOUNG_FIN"));
        }
        ("56", _) => {}
        (_, Signal::Enter) => {
            let d = Dance::new(w, r);
            let haste = 1. - (t.value("press") * 0.04).min(0.3);
            let limit = if d.paired { t.frame_start(3) } else { t.limit } * haste;
            // The light-sword chain changes on the update past the third
            // cel. At exactly 39 ms the previous slash still owns the pose.
            out.push(Command::Limit(if d.light_pair() {
                limit.next_up()
            } else {
                limit
            }));
            if t.index == 0 {
                out.push(Command::Local("step", w.dt()));
            }
            if !d.paired || d.light_pair() || t.index == 0 {
                d.swing(w, t, t.index as u32, 0., out);
            }
        }
        (_, Signal::Button("A" | "X")) => out.push(Command::Local("press", t.value("press") + 1.)),
        (_, Signal::Clock) if t.variant() == 1 && t.index > 0 && t.elapsed == 0. => {
            let d = Dance::new(w, r);
            if d.paired && !d.light_pair() {
                d.swing(w, t, t.index as u32, 0., out);
            }
        }
        _ => {}
    }
}

fn mirage(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    match s {
        Signal::Enter => {
            out.push(Command::ClockAt(t.frame_start(1)));
            Dance::new(w, t.request()).swing(w, t, 0, 0., out);
        }
        // The old pose still owns frame 3. The next passive update
        // replaces the animation and displays the new blade at frame 0.
        Signal::Clock if t.frame >= 3 && t.value("final") == 0. => {
            let d = Dance::new(w, t.request());
            let i = t.value("swing") as u32 + 1;
            if i < d.slashes {
                let blade = BLADES[i as usize % 8];
                out.push(Command::Local("swing", i as f64));
                out.push(Command::ObjectMotion(
                    format!("illusionslash0{blade}vp2beamswd_00"),
                    t.rate,
                ));
                out.push(Command::ClockAt(-w.dt()));
                d.swing(w, t, i, 0., out);
            } else {
                out.push(Command::Local("final", 1.));
                out.push(Command::ObjectMotion(
                    "illusionslashfinalvp2beamswd_00".into(),
                    t.rate,
                ));
                out.push(Command::ClockAt(-w.dt()));
                // The last wind comes straight from the finishing blade, not a
                // fourth silhouette. The caster is already free to move.
                out.push(
                    Spawn::new(25535, "attack1_sol")
                        .path(wind_name(0))
                        .from(t.pose)
                        .depth(-1)
                        .speed(200.)
                        .map_hit(|s| s.pause(40.))
                        .into(),
                );
            }
        }
        Signal::Frame(6) if t.value("final") != 0. => {
            Dance::new(w, t.request()).end(w, t, 0., out);
        }
        _ => {}
    }
}

fn object(w: &World, t: &Track, id: u32, s: Signal<'_>, out: &mut Vec<Command>) {
    if t.variant() != 1 && (w.actor().weapon != "light" || mastery(w) < 7 || learned(w, 239) == 0) {
        return;
    }
    match (id, s) {
        (109128303, _) => mirage(w, t, s, out),
        (109050167, Signal::Frame(f))
            if t.marker(f, "createSlash1").is_some()
                || t.variant() == 1
                    && ["createSlash2", "createSlash3"]
                        .iter()
                        .any(|name| t.marker(f, name).is_some()) =>
        {
            let group = t.value("group") as usize;
            if t.variant() == 1 && (group == 2 && f == 5 || group == 3 && ![3, 5, 6].contains(&f)) {
                return;
            }
            let kind = [1, 2, 0, 0][group];
            let rate = if casting(w, t) { t.value("rate") } else { 1. };
            let mut o = Spawn::new(25535, "attack1_sol")
                .path(wind_name(kind))
                .from(t.pose)
                .depth(-1)
                .scale(t.scale)
                .rate(rate)
                .speed(200.)
                .draw_first()
                .map_hit(|s| s.pause(40.));
            if w.actor().weapon != "light" {
                o = o.next_update();
            }
            o.stage.previous_interval = true;
            o.stage.order = -1;
            out.push(o.into());
        }
        (25535 | 20033..=20036, Signal::Update) => {
            let dx = (t.elapsed * 0.2).trunc() * t.pose.dir as f64;
            out.push(Command::Position([t.from.x + dx, t.pose.y, t.pose.z]));
        }
        (109050167, Signal::Enter) => out.push(Command::ClockAt(-w.dt())),
        (20037, Signal::Clock)
            if w.actor().weapon == "light" && t.freeze > 0. && t.freeze < w.dt() =>
        {
            // The wave continues after recovery. The last fraction of its
            // hit stop must not cost a full idle update between pulses.
            out.extend([Command::ClockAt(t.elapsed - t.freeze), Command::Pause(0.)]);
        }
        (20037, Signal::Update) => {
            let velocity = if w.actor().weapon == "short" && mastery(w) >= 7 {
                220.
            } else {
                500.
            };
            let dx =
                ((t.elapsed + t.value("initial")) * velocity / 1000.).trunc() * t.pose.dir as f64;
            out.push(Command::Position([t.from.x + dx, t.pose.y, t.pose.z]));
        }
        (_, Signal::Contact(i)) => {
            if id == 20037 {
                let mut o = Spawn::new(30582,"attack2_sol")
                    .path(&t.stage.motion)
                    .hide()
                    .lock(i)
                    .life(t.value("step"))
                    .map_hit(|mut hit| {
                        hit.slot = "passiveobject/character/swordman/attackinfo/stateoflimitillusionslashwave.atk".into();
                        hit.pause(40.)
                    });
                if w.actor().weapon != "light" {
                    o = o.next_update().delay(0.000001);
                }
                o.stage.order = -2;
                out.push(o.into());
            }
            if t.variant() == 1 && t.strike().is_some_and(|a| a.key.ends_with("_sol")) {
                let name = match w.actor().weapon.as_str() {
                    "short" => "immobile",
                    "katana" => "wound",
                    "heavy" => "slow",
                    "blunt" => "stun",
                    _ => "shock",
                };
                out.push(Command::Status(i, name, 2000.));
            }
        }
        _ => {}
    }
}
