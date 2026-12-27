use super::*;

pub(crate) fn init(w: &World) -> Vec<Command> {
    let mut out = vec![];
    let id = w.selection().key.id;
    if id != 47 && learned(w, 47) > 0 && learned(w, 92) > 0 {
        let count = if w.flag("initialBrands") {
            w.var("initialBrands") - 1.
        } else {
            5.
        };
        out.extend([
            Command::Buff("brand", -1.),
            Command::Set("brands", count),
            Command::Set("nextBrand", level(w, 47, 2)),
        ]);
    }
    if (id != 52 || w.flag("waveAttack")) && learned(w, 52) > 0 {
        out.push(Command::Buff("wave", -1.));
        if id != 53 && learned(w, 53) > 0 {
            out.push(Command::Buff("mind", level(w, 53, 1)));
        }
        let due = |key, default| {
            if w.flag(key) {
                w.var(key) - 1.
            } else {
                default
            }
        };
        let wave = w.flag("waveAttack") || matches!(id, 62 | 241) && !w.flag("waveDisabled");
        if wave {
            out.extend([
                Command::Set("waveAttack", 1.),
                Command::Set("nextWave", due("waveDue", 300.)),
                Command::Set("nextBolt", due("boltDue", level(w, 230, 5) / 2.)),
            ]);
        } else if id == 230 {
            out.extend([
                Command::Set("passiveBolt", 1.),
                Command::Set("nextBolt", level(w, 230, 5)),
            ]);
        }
    }
    out
}

pub(super) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    if t.object.is_some() || !matches!(s, Signal::Exit) {
        return;
    }
    match t.skill() {
        47 if t.index == 1 => out.extend([
            Command::Buff("brand", -1.),
            brands(w, 1.),
            Command::Set("nextBrand", w.now() + level(w, 47, 2)),
        ]),
        52 => out.extend([
            Command::Buff("wave", -1.),
            Command::Set("waveAttack", 1.),
            Command::Set("nextWave", w.now()),
            Command::Set("nextBolt", w.now() + level(w, 230, 5)),
        ]),
        _ => {}
    }
}
pub(crate) fn tick(w: &World, out: &mut Vec<Command>) {
    if w.actor().hp <= 0 {
        return;
    }
    if w.has("brand") && w.var("brands") < 5. && w.now() >= w.var("nextBrand") {
        out.extend([
            brands(w, 1.),
            Command::Set("nextBrand", w.now() + level(w, 47, 2)),
        ]);
    }
    if learned(w, 53) > 0
        && let Some(t) = w.active()
        && matches!(t.skill(), 32 | 52 | 62 | 57 | 74)
        && w.var("mindCast") != t.origin.cast as f64
    {
        out.extend([
            Command::Set("mindCast", t.origin.cast as f64),
            Command::Buff("mind", level(w, 53, 1)),
        ]);
    }
    if !w.has("wave") {
        return;
    }
    if (w.flag("waveAttack") || w.flag("passiveBolt"))
        && learned(w, 230) > 0
        && w.now() >= w.var("nextBolt")
    {
        out.push(Command::Set("nextBolt", w.now() + level(w, 230, 5)));
        let p = w.actor().pose;
        let target = w
            .targets()
            .iter()
            .enumerate()
            .filter(|(_, t)| {
                t.hp > 0
                    && t.mode != "immune"
                    && (t.pose.x - p.x).hypot(t.pose.y - p.y) <= level(w, 52, 1) / 2.
            })
            .max_by_key(|(i, t)| (t.start_hp, std::cmp::Reverse(*i)));
        if let Some((_, t)) = target {
            let mut at = t.pose;
            at.dir = p.dir;
            at.z = 0.;
            out.push(
                // This passive has its own attack table, with no weapon cue fallback.
                Spawn::new(25916, "attack")
                    .map_hit(|mut s| {
                        s.sound = Some(String::new());
                        s
                    })
                    .source(linked(w, 230, None).unwrap())
                    .from(at)
                    .into(),
            );
        }
    }
    if w.flag("waveAttack")
        && w.now() >= w.var("nextWave")
        && let Some(r) = linked(w, 52, None)
    {
        let mp = (record(r.key).manifest["maintenance"][0]
            .as_f64()
            .unwrap_or(2.)
            / 2.)
            .round()
            .max(1.) as i64;
        if !w.has_mp(mp) {
            out.push(Command::Set("waveAttack", 0.));
            return;
        }
        out.extend([
            Command::Add("nextWave", 500.),
            Command::Mp(-mp),
            Spawn::new(0, "attack")
                .path("dotareaquake")
                .strike(Strike::new(178, "attack"))
                .radius(265.)
                .follow()
                .life(230.)
                .relay()
                .source(r)
                .into(),
        ]);
    }
}
