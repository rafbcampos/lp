use lp_cli::acknowledgements;

#[test]
fn every_crate_in_the_app_is_credited_and_the_ported_models_with_their_notice() {
    let credited = acknowledgements::crates().expect("cargo lists them");
    let names: Vec<&str> = credited.iter().map(|one| one.name.as_str()).collect();
    for shipped in ["mi-plaits-dsp", "serde", "zip", "rtrb", "libm"] {
        assert!(names.contains(&shipped), "{shipped} is missing from {names:?}");
    }
    for unshipped in ["criterion", "proptest", "syn"] {
        assert!(!names.contains(&unshipped), "{unshipped} is not in the app");
    }
    let models = credited.iter().find(|one| one.name == "mi-plaits-dsp").expect("credited");
    assert_eq!(models.licence, "MIT");
    assert!(models.notice.contains("Copyright (c) 2022 Oliver Rockstedt"));
    assert!(models.notice.contains("this permission notice shall be included"));
    for one in credited {
        assert!(!one.notice.is_empty() || !one.authors.is_empty(), "{} credits nobody", one.name);
    }
}

#[test]
fn every_ported_module_is_credited_with_its_licence_notice() {
    let ports = acknowledgements::ports().expect("the credit files read");
    let space = ports.iter().find(|one| one.name.contains("Galactic3")).expect("credited");
    assert_eq!(space.licence, "MIT");
    assert_eq!(space.authors, ["Chris Johnson"]);
    assert!(space.notice.contains("Copyright (c) 2018 Chris Johnson"));
    assert!(space.notice.contains("this permission notice shall be included"));
}

#[test]
fn the_ported_clipper_and_colour_stage_are_credited_with_their_licence_notice() {
    let ports = acknowledgements::ports().expect("the credit files read");
    for work in ["ClipOnly2", "Pressure6"] {
        let port = ports.iter().find(|one| one.name.contains(work)).expect("credited");
        assert_eq!(port.licence, "MIT");
        assert_eq!(port.authors, ["Chris Johnson"]);
        assert!(port.notice.contains("Copyright (c) 2018 Chris Johnson"), "{work}");
    }
}
