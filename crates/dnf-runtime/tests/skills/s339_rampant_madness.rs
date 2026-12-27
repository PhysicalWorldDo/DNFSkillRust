use dnf_runtime::{Scenario, Session};

#[test]
fn rampant_madness_opens_twice_and_registers_each_blast_after_its_floor() {
    let media = crate::media();
    for empty in [false, true] {
        let mut scene = Scenario::new("0:3:339".parse().unwrap(), 0).unwrap();
        scene.options["stepMs"] = 4.into();
        scene.options["targets"] = if empty {
            serde_json::json!([])
        } else {
            serde_json::json!([{"dx":100,"mode":"lock"}])
        };
        let mut session = Session::new(media.clone(), scene).unwrap();
        session.play_to(1900.);
        let r = session.report();
        assert!(r.refused.is_empty() && r.missing.is_empty());
        let times = |layer: &str| {
            r.effects
                .iter()
                .filter(|(_, path)| path.ends_with(layer))
                .map(|e| e.0)
                .collect::<Vec<_>>()
        };
        for layer in [
            "rampantmadnessattackb_04.ani",
            "rampantmadnessattackc_03.ani",
            "rampantmadnessattackc_04.ani",
            "rampantmadnessattackc_05.ani",
        ] {
            let pair = times(layer);
            assert_eq!(pair.len(), 2, "{layer}");
            assert_eq!(pair[1] - pair[0], 4., "{layer}");
        }
        assert_eq!(r.objects.len(), 2);
        assert_eq!(r.contacts.len(), if empty { 0 } else { 6 });
        for (i, id, layer) in [
            (0, 109061701, "rampantmadnessattackbbottom_00.ani"),
            (1, 109061702, "rampantmadnessattackcbottom_00.ani"),
        ] {
            let floor = times(layer);
            assert_eq!(floor.len(), 1);
            assert_eq!(r.objects[i], (floor[0] + 4., id));
            if !empty {
                assert_eq!(r.contacts[i].0, floor[0] + 8.);
            }
        }
    }
}
