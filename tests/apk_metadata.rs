use std::path::PathBuf;

#[test]
fn apk_info_fixture_parses_label_and_icon() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("apk-info-clean.apk");
    let apk = apk_info::Apk::new(&path).unwrap();
    let label = apk.get_application_label();
    let icon = apk.get_application_icon();
    eprintln!("label={label:?} icon={icon:?}");
    assert!(label.is_some() || icon.is_some(), "fixture should expose manifest metadata");
}
