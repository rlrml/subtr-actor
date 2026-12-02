use super::*;

fn platform_prop(platform: &str) -> (String, HeaderProp) {
    (
        "Platform".to_owned(),
        HeaderProp::Byte {
            kind: "OnlinePlatform".to_owned(),
            value: Some(platform.to_owned()),
        },
    )
}

#[test]
fn find_player_stats_matches_switch_nnx_and_legacy_switch_platforms() {
    let switch_id = RemoteId::Switch(boxcars::SwitchId {
        online_id: 987654321,
        unknown1: Vec::new(),
    });
    let nnx_entry = vec![
        platform_prop("OnlinePlatform_NNX"),
        ("OnlineID".to_owned(), HeaderProp::QWord(987654321)),
        (
            "Name".to_owned(),
            HeaderProp::Str("SwitchPlayer".to_owned()),
        ),
    ];
    let legacy_entry = vec![
        platform_prop("OnlinePlatform_Switch"),
        ("OnlineID".to_owned(), HeaderProp::QWord(987654321)),
        (
            "Name".to_owned(),
            HeaderProp::Str("SwitchLegacy".to_owned()),
        ),
    ];

    let matched_nnx =
        find_player_stats(&switch_id, &"SwitchPlayer".to_owned(), &vec![nnx_entry]).unwrap();
    assert_eq!(
        matched_nnx.get("Name"),
        Some(&HeaderProp::Str("SwitchPlayer".to_owned()))
    );

    let matched_legacy =
        find_player_stats(&switch_id, &"SwitchLegacy".to_owned(), &vec![legacy_entry]).unwrap();
    assert_eq!(
        matched_legacy.get("Name"),
        Some(&HeaderProp::Str("SwitchLegacy".to_owned()))
    );
}

#[test]
fn get_prop_missing_error_names_the_requested_property_without_typo() {
    let error = get_prop("Platform", &[]).unwrap_err();
    assert_eq!(error, "Couldn't find Platform property");
}
