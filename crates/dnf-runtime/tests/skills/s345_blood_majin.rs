use dnf_runtime::{Scenario, Session};

#[test]
fn sword_linked_blood_majin_counts_final_pulses_from_registration() {
    let media = crate::media();
    for step in [4.2, 19.5] {
        let mut scene = Scenario::new("0:3:345".parse().unwrap(), 0).unwrap();
        scene.options["stepMs"] = step.into();
        scene.options["targets"] = serde_json::json!([{"dx":100,"mode":"lock"}]);
        let mut s = Session::new(media.clone(), scene).unwrap();
        s.replay();
        let r = s.report();
        assert!(r.refused.is_empty() && r.missing.is_empty());
        assert_eq!(r.objects.iter().filter(|x| x.1 == 109062048).count(), 1);
        let born = r.objects.iter().find(|x| x.1 == 109062048).unwrap().0;
        let hits: Vec<_> = r.hits.iter().filter(|h| h.2 == "attack4").collect();
        assert_eq!(hits.len(), 8);
        assert!(hits[0].0 > born);
        for (n, hit) in hits.iter().enumerate() {
            let error = hit.0 - born - n as f64 * 150.;
            assert!(
                (-1e-6..=step + 1e-6).contains(&error),
                "{step} {n} {hits:?}"
            );
        }
    }
}
