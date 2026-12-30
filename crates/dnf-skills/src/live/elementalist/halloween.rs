//! Halloween Buster VP2. Only the stationary field deals damage.
use super::*;

const DIR: &str = "passiveobject/character/mage/animation/elementalpotential/vp/ep_halloweenbuster";

pub(super) fn prepare(p: &mut Plan) -> Result<(), &'static str> {
    let [start, throw] = p.stages.as_mut_slice() else {
        return Err("invalidRule");
    };
    match p.request.variant {
        1 => start
            .cues
            .push((When::Enter, Command::Buff("invincible", 1000.))),
        2 => {
            let field = throw
                .cues
                .iter_mut()
                .find_map(|(_, op)| match op {
                    Command::Spawn(u) if u.id == 109127726 => Some(u),
                    _ => None,
                })
                .ok_or("invalidRule")?;
            // Launches share the field's hit stop. Once airborne each
            // pumpkin completes its own 600 ms descent uninterrupted.
            for i in 0..12 {
                field
                    .stage
                    .cues
                    .push((When::Time(6. + 132. * i as f64), pumpkin(i).into()));
            }
        }
        _ => {}
    }
    Ok(())
}

fn pumpkin(i: usize) -> Spawn {
    // One repeatable scatter pattern, in local coordinates. The native
    // spread changes per cast, independently of the eight area checks.
    let (kind, x, y, z, to, scale) = [
        ('b', -410., 72., 471., -169., 0.8811),
        ('a', 436., -44., 495., 129., 1.0903),
        ('c', -438., -69., 434., -133., 0.9581),
        ('b', -426., -52., 497., -248., 1.0022),
        ('a', 533., 42., 490., 287., 1.0463),
        ('c', -541., 0., 467., -59., 0.9912),
        ('a', 362., 14., 462., 143., 0.9912),
        ('b', 691., 15., 487., 196., 1.0242),
        ('a', -220., 46., 499., -31., 0.9692),
        ('c', 558., 55., 494., 37., 1.0903),
        ('c', 623., 23., 468., 150., 0.9031),
        ('a', 380., 26., 497., 280., 1.0352),
    ][i];
    let mut rock = Spawn::new(109127727, "")
        .path(format!("{DIR}{kind}_meteor_base01_vp.ani"))
        .at(x, y, z)
        .scale(scale);
    rock.stage.duration = Some(600.);
    rock.waypoints = vec![(0., [0.; 3]), (600., [to - x, 0., -z])];
    for at in [4., 170., 340., 510.] {
        let mut trail = Effect::new(format!("{DIR}_particle01_vp.ani")).at(0., 0., 20.);
        trail.life = Some(840.);
        rock = rock.on(When::Time(at), Command::Effect(trail));
    }
    let mut burst = Effect::new(format!("{DIR}_explosion_04_vp.ani")).scale(scale);
    burst.life = Some(960.);
    rock.on(When::Exit, Command::Effect(burst))
}
