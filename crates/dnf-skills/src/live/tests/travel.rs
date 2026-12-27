use super::*;

#[test]
fn contact_handoff_cannot_move_the_attempt_onto_an_out_of_reach_target() {
    static TRIAL: LazyLock<Trial> = LazyLock::new(|| {
        Trial::new(json!({"stages":[
            {"motion":"try","ms":40,"hit_handoff":true,
             "travel":[[0,[0,0,0]],[36,[10,0,0]],[40,[150,0,0]]],
             "attacks":[{"box":[0,-20,0,12,40,60]}]},
            {"motion":"loop","ms":20,"when":"hit","dx":15},
            {"motion":"recover","ms":20,"when":"hit","dx":10}
        ]}))
    });
    for dir in [-1, 1] {
        let d = f64::from(dir);
        for (offset, expected_dx, hit) in [(10., 175., true), (150., 10., false)] {
            let mut w = world(&*TRIAL, dir, &[offset * d]);
            assert!(w.input("A", true));
            w.advance(80.);
            assert_eq!(w.actor().pose.x, 613. + expected_dx * d);
            assert_eq!(contacts(&w).len(), usize::from(hit));
            assert!(w.active().is_none());
        }
    }
}

#[test]
fn delayed_slide_matches_both_observed_axis_clocks() {
    // 1:1:5. Each pair is accumulated axis_step.dt_ms and the corresponding
    // axis_stepped.x minus the entry X. Only the axis parameters enter the rule.
    let primary = [
        (4, 8),
        (9, 18),
        (12, 24),
        (16, 31),
        (20, 39),
        (26, 50),
        (30, 57),
        (33, 62),
        (38, 70),
        (42, 77),
        (45, 82),
        (50, 89),
        (54, 95),
        (58, 101),
        (63, 108),
        (66, 112),
        (70, 118),
        (75, 124),
        (79, 129),
        (83, 134),
        (87, 139),
        (91, 143),
    ];
    let repeat = [
        (4, 8),
        (10, 20),
        (14, 28),
        (17, 33),
        (22, 42),
        (25, 48),
        (30, 57),
        (35, 65),
        (38, 70),
        (42, 77),
        (46, 83),
        (50, 89),
        (55, 97),
        (59, 103),
        (64, 110),
        (67, 114),
        (72, 120),
        (76, 126),
        (79, 129),
        (85, 137),
        (88, 140),
    ];
    fn slide(ms: f64, at: f64) -> Trial {
        Trial::new(
            json!({"stages":[{"motion":"slide","ms":ms,"rate":255.100006,
            "axis":{"at":at,"speed":800,"accel":-10204,"stop_ms":200},
            "attacks":[{"box":[0,-12,0,10,24,60]}]}]}),
        )
    }
    static PRIMARY: LazyLock<Trial> = LazyLock::new(|| slide(402.926, 311.461));
    static REPEAT: LazyLock<Trial> = LazyLock::new(|| slide(400.417, 311.668));
    for (rule, start, samples) in [
        (&*PRIMARY, 311.461, &primary[..]),
        (&*REPEAT, 311.668, &repeat[..]),
    ] {
        for dir in [-1, 1] {
            let mut config = settings(dir, &[150., -150.], None);
            config.update_steps = vec![310., start - 310.];
            let mut last = 0;
            for &(time, _) in samples {
                config.update_steps.push(f64::from(time - last));
                last = time;
            }
            let mut w = World::new(Arc::new(Media), rule, config);
            assert!(w.input("A", true));
            w.advance(start);
            assert_eq!(w.actor().pose.x, 613.);
            assert!(contacts(&w).is_empty());
            let mut elapsed = 0;
            for &(time, dx) in samples {
                w.advance(f64::from(time - elapsed));
                assert_eq!(w.actor().pose.x, 613. + f64::from(dir * dx), "{time}");
                elapsed = time;
            }
            assert_eq!(contacts(&w), ["t0"]);
            w.advance(5.);
            assert!(w.active().is_none());
            assert_eq!(
                w.actor().pose.x,
                613. + f64::from(dir * samples.last().unwrap().1)
            );
        }
    }
}

#[test]
fn local_path_uses_the_turned_stage_origin_before_spawns_and_contacts() {
    static TRIAL: LazyLock<Trial> = LazyLock::new(|| {
        Trial::new(json!({"stages":[
            {"motion":"rise","ms":10,"z":40},
            {"motion":"turn","ms":40,"turn":true,"frame":1,"rate":200,
             "dx":25,"dy":-5,"arc":90,"z":0,
             "travel":[[0,[0,0,0]],[10,[0,0,0]],[20,[100,10,30]],[40,[25,-5,-40]]],
             "objects":[{"id":2,"motion":"spark","at":20,"ms":10}],
             "attacks":[{"box":[0,-20,0,10,40,60]}]},
            {"motion":"land","ms":10,"dx":10}
        ]}))
    });
    for dir in [-1, 1] {
        let d = f64::from(dir);
        let mut w = world(&*TRIAL, dir, &[-150., 150.]);
        assert!(w.input("A", true));
        w.advance(20.);
        let p = w.actor().pose;
        assert_eq!((p.x, p.y, p.z, p.dir), (613., 255., 40., -dir));
        w.advance(5.);
        let p = w.actor().pose;
        assert_eq!((p.x, p.y, p.z), (613. - 50. * d, 260., 55.));
        assert!(contacts(&w).is_empty());
        w.advance(5.);
        let p = w.objects()[0].track.pose;
        assert_eq!((p.x, p.y, p.z, p.dir), (613. - 100. * d, 265., 70., -dir));
        assert_eq!(contacts(&w), ["t0"]);
        w.advance(20.);
        let p = w.actor().pose;
        assert_eq!((p.x, p.y, p.z), (613. - 25. * d, 250., 0.));
        w.advance(10.);
        assert_eq!(w.actor().pose.x, 613. - 35. * d);
        assert!(w.active().is_none() && w.objects().is_empty());
    }
}

#[test]
fn axis_stops_at_the_first_limit_and_preserves_the_jump() {
    static TRIAL: LazyLock<Trial> = LazyLock::new(|| {
        Trial::new(json!({"stages":[
            {"motion":"a","ms":40,"frame":1,"rate":200,"dy":10,"arc":25,"dx":500,
             "axis":{"at":10,"speed":800,"accel":0,"stop_ms":15}},
            {"motion":"b","ms":40,"axis":{"at":0,"speed":-500,"accel":0,"stop_ms":35,"run_ms":10}}
        ]}))
    });
    let mut w = world(&*TRIAL, 1, &[]);
    assert!(w.input("A", true));
    w.advance(10.);
    assert_eq!(w.actor().pose.x, 613.);
    w.advance(10.);
    let p = w.actor().pose;
    assert_eq!((p.x, p.y, p.z), (629., 260., 25.));
    w.advance(20.);
    let p = w.actor().pose;
    assert_eq!((p.x, p.y, p.z), (637., 265., 0.));
    w.advance(40.);
    assert_eq!(w.actor().pose.x, 632.);
}

#[test]
fn recorded_displacement_respects_room_and_floor_bounds() {
    static TRIAL: LazyLock<Trial> = LazyLock::new(|| {
        Trial::new(json!({"stages":[
            {"motion":"dash","ms":25,"travel":[[0,[0,0,0]],[10,[1000,300,-20]],[25,[1900,-500,0]]]}
        ]}))
    });
    for (dir, x) in [(1, 1371.), (-1, 196.)] {
        let mut w = world(&*TRIAL, dir, &[]);
        assert!(w.input("A", true));
        w.advance(10.);
        let p = w.actor().pose;
        assert_eq!((p.x, p.y, p.z), (x, 368., 0.));
        w.advance(15.);
        assert_eq!((w.actor().pose.x, w.actor().pose.y), (x, 143.));
    }
}

#[test]
fn actor_motion_requires_a_complete_path_or_one_valid_axis() {
    let mut stage = json!({"motion":"a","ms":30});
    let decode = |s: &Value| Cast::decode(&fixture(json!({"stages":[s]})), 0);
    for bad in [
        json!([[0, [0, 0, 0]]]),
        json!([[1, [0, 0, 0]], [30, [2, 1, 0]]]),
        json!([[0, [0, 1, 0]], [30, [2, 1, 0]]]),
        json!([[0, [0, 0, 0]], [29, [2, 1, 0]]]),
        json!([[0, [0, 0, 0]], [31, [2, 1, 0]]]),
        json!([
            [0, [0, 0, 0]],
            [10, [0, 1, 0]],
            [10, [1, 2, 3]],
            [30, [2, 1, 0]]
        ]),
    ] {
        stage["travel"] = bad;
        assert_eq!(decode(&stage).err(), Some("invalidRule"));
    }
    stage["travel"] = json!([[0, [0, 0, 0]], [30, [2, 1, 0]]]);
    assert!(decode(&stage).is_ok());
    stage["axis"] = json!({"at":10,"speed":80,"accel":-20,"stop_ms":40});
    assert_eq!(decode(&stage).err(), Some("invalidRule"));
    stage["travel"] = json!([]);
    assert!(decode(&stage).is_ok());
    for (name, value) in [("at", -1), ("at", 30), ("stop_ms", 0), ("run_ms", -1)] {
        let mut invalid = stage.clone();
        invalid["axis"][name] = json!(value);
        assert_eq!(decode(&invalid).err(), Some("invalidRule"));
    }
    stage["ms"] = Value::Null;
    assert_eq!(decode(&stage).err(), Some("invalidRule"));
}
