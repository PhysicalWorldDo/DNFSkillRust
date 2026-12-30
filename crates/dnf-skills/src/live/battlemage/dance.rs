//! Apostle Dance. Only the stab selects the target for the volley.
//! The Primitive Chasers survive recovery and turn into separate blasts.
use super::*;

const DIR: &str = "passiveobject/character/mage/animation/avatardance/";
const PRIMITIVE: u32 = 109070310;
const BLAST: u32 = 109070311;
// Stable spread within the observed random fan, in caster-local space.
// Backward offset, height, victim offset and height, missed shot landing.
const FAN: [[f64; 6]; 10] = [
    [36., 76., 1., 56., 79., -27.],
    [51., 79., 23., 67., 87., 44.],
    [55., 62., 2., 9., 124., -48.],
    [65., 53., 5., 107., 78., 51.],
    [71., 105., 11., 96., 135., 42.],
    [86., 91., -28., 46., 262., -29.],
    [107., 56., -13., 18., 327., 28.],
    [115., 62., 18., 104., 345., 29.],
    [120., 103., 16., 12., 366., 36.],
    [124., 68., 9., 99., 379., 31.],
];

pub(super) fn prepare(w: &World, p: &mut Plan) -> Result<(), &'static str> {
    let v = p.request.variant;
    if p.stages.len() != [8, 4, 7].get(v as usize).copied().ok_or("invalidRule")? {
        return Err("invalidRule");
    }
    if v != 0 {
        p.interrupt = w.active().is_some_and(|a| {
            a.stage.name == "battleMageBasic"
                && a.index == 1
                && a.frame == 4
                && !a.first_contact.is_empty()
        });
    }
    // Scenery may independently stop the weapon and produce a chaser.
    // Use the same live windows as the stage, without adding a bag hit.
    if !w.targets().is_empty() {
        for (index, stage) in p.stages.iter_mut().enumerate() {
            let mut checks = Vec::new();
            for (when, cmd) in &stage.cues {
                if let Command::Install(hit) = cmd {
                    if hit.box6.is_some() {
                        checks.push((*when, Command::Trigger("danceArea")));
                    } else if index == if v == 2 { 1 } else { 2 } {
                        checks.push((*when, Command::Trigger("danceCross")));
                        if v != 1 {
                            checks.push((
                                When::Time(if v == 2 { 94. } else { 73. }),
                                Command::Trigger("danceReach"),
                            ));
                        }
                    } else {
                        checks.push((*when, Command::Trigger("danceSlam")));
                    }
                }
            }
            stage.cues.extend(checks);
        }
    }
    Ok(())
}

fn launch(w: &World, out: &mut Vec<Command>) {
    twinkle::spend(w, FORMATION.len(), out);
    for (i, &[back, z, ..]) in FAN.iter().enumerate() {
        out.push(
            Spawn::new(PRIMITIVE, "")
                .path(format!("{DIR}chaserstart_03.ani"))
                .rate(1.98)
                .at(-back, 1., z)
                .scale(0.35)
                .life(1700.)
                .on(When::Enter, Command::Local("spoke", i as f64))
                .on(
                    When::Time(181.),
                    Command::ObjectMotion(format!("{DIR}chaserloop_04.ani"), 1.98),
                )
                .into(),
        );
    }
}

fn fly(w: &World, t: &Track, out: &mut Vec<Command>) {
    let i = t.value("spoke") as usize;
    let [back, height, dx, dz, mx, my] = FAN[i];
    let p = t.from;
    let dir = f64::from(p.dir);
    let age = w.now() - t.start;
    if age >= 1650. {
        out.push(Command::Finish);
        return;
    }
    if t.limit < 1500. {
        out.push(Command::Limit(1700.));
    }
    let x = p.x - back * dir;
    let z = 2. * height - 55.;
    let fire = t.value("volley");
    if fire == 0. {
        if let Some(actor) = w
            .active()
            .filter(|a| a.origin.cast == t.origin.cast && a.index == 3 && a.elapsed >= 362.)
        {
            out.push(Command::Local("volley", w.now()));
            out.push(Command::Local("lock", actor.value("pushTarget")));
        }
        let u = (age / (320. + i as f64 * 49.)).min(1.);
        out.push(Command::Position([
            p.x - back * dir * u,
            p.y,
            p.z + (z - p.z) * u,
        ]));
        return;
    }
    let victim = (t.value("lock") as usize).checked_sub(1);
    let (tx, ty, tz) = if let Some(v) = victim {
        let target = w.targets()[v].pose;
        (target.x + dx * dir, target.y + 1., target.z + dz)
    } else {
        (p.x + (back + mx) * dir, p.y + my - 1., 0.)
    };
    // Measured flight is shorter for the shots already near the victim.
    let u = ((w.now() - fire) / ((tx - x).abs() / 1.78).max(4.)).min(1.);
    let pos = [
        x + (tx - x) * u * u,
        p.y + (ty - p.y) * u,
        z + (tz - z) * u * u,
    ];
    out.push(Command::Position(pos));
    if u < 1. {
        return;
    }
    let mut boom =
        Spawn::new(BLAST, "")
            .scale(1.5)
            .at((tx - t.pose.x) * dir, ty - t.pose.y, tz - t.pose.z);
    if let Some(v) = victim {
        let mut hit = Strike::new(-1, "").pause(0.);
        hit.direct = Some(v);
        boom = boom
            .path(format!("{DIR}boom_00.ani"))
            .life(1080.)
            .strike(hit);
    } else {
        boom = boom.path(format!("{DIR}boombottom_01.ani")).life(1020.);
        if i == 0 {
            out.push(
                Spawn::new(109070315, "")
                    .path(format!("{DIR}nonetargetdummy.ani"))
                    .at(
                        (p.x - t.pose.x) * dir + back + 220.,
                        p.y - 1. - t.pose.y,
                        -t.pose.z,
                    )
                    .life(301.)
                    .into(),
            );
        }
    }
    out.extend([boom.into(), Command::Finish]);
}

fn scenery(w: &World, t: &Track, kind: &str, out: &mut Vec<Command>) {
    let area = match kind {
        "danceArea" => {
            let Some(area) = t.stage.cues.iter().rev().find_map(|(_, cmd)| match cmd {
                Command::Install(h) if h.open <= t.elapsed + 0.01 => h.box6,
                _ => None,
            }) else {
                return;
            };
            area
        }
        "danceCross" => [-207.6, -108., -26.4, 627.6, 144., 178.8],
        "danceReach" => [-208.8, -108., -40.8, 662.4, 144., 194.4],
        "danceSlam" if t.variant() == 2 => [-192., -108., -98.4, 748.8, 216., 476.4],
        "danceSlam" => [-104.4, -90., -98.4, 624., 180., 476.4],
        _ => return,
    };
    // The first sweep tips the left prop. Subsequent attacks intersect
    // its displaced hurt box until the end of the dance.
    let collided = if t.pose.dir < 0 && t.value("danceTipped") > 0. {
        let prop = bounds(
            [145., 282., -9., 63., 16., 42.],
            VolumeOrigin::new(0., 0., 0., 1),
        );
        let p = t.pose;
        dnf_sim::control::overlaps(
            bounds(
                scale_box(area, t.scale),
                VolumeOrigin::new(p.x, p.y, p.z, p.dir),
            ),
            prop,
        )
    } else {
        overlaps_prop(t, area)
    };
    if collided {
        out.push(Command::Local("danceTipped", 1.));
        if t.variant() != 2 {
            out.push(Command::Pause(100.));
        }
        store_chasers(w, t, 1, out);
    }
}

pub(super) fn event(w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
    // A weapon hit freezes the animation but the caster keeps moving.
    // Read the stage path on world time for the thrust, ascent and descent.
    if t.origin.entity == 0
        && matches!((t.variant(), t.index), (0, 3 | 5 | 7) | (1, 3))
        && (s == Signal::Travel || (s == Signal::Clock && t.freeze > 0.))
        && w.now() - t.start > t.elapsed + 0.01
        && let Some(record) = six_profession_catalog().find(t.request().key)
        && let Ok(cast) = rule(record, t.variant())
    {
        out.push(Command::Position(
            cast.stages[t.index].position_at(t, w.now() - t.start),
        ));
    }
    match (t.object, s) {
        (Some(PRIMITIVE), Signal::Update) => fly(w, t, out),
        (Some(BLAST), Signal::Contact(i)) => {
            store_chasers(w, t, 1, out);
            let mut r = t.request();
            r.key.id = 320;
            r.level = 1;
            r.variant = 0;
            let mut hit = Strike::new(-1, "").pause(0.);
            hit.direct = Some(i);
            let relay = Spawn::new(30582, "")
                .source(r)
                .from(w.actor().pose)
                .hide()
                .life(12.)
                .strike(hit);
            out.push(Command::Schedule(w.now() + 4., vec![relay.into()]));
        }
        (None, Signal::Enter) if t.variant() == 1 && t.index == 1 => launch(w, out),
        (None, Signal::Trigger(kind)) => scenery(w, t, kind, out),
        (None, Signal::Contact(i)) => {
            if t.variant() == 1 && t.index == 3 {
                let old = (t.value("pushTarget") as usize).checked_sub(1);
                if old.is_none_or(|j| w.targets()[j].start_hp < w.targets()[i].start_hp) {
                    out.push(Command::Local("pushTarget", (i + 1) as f64));
                }
            }
            store_chasers(w, t, 1, out);
        }
        _ => {}
    }
}
