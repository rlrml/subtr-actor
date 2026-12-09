use super::*;
use boxcars::{Ps4Id, PsyNetId, RemoteId, SwitchId};

fn string_cmp<T: Debug>(a: &T, b: &T) -> Ordering {
    format!("{a:?}").cmp(&format!("{b:?}"))
}

fn sample_ids() -> Vec<RemoteId> {
    vec![
        RemoteId::Steam(76561198980777579),
        RemoteId::Steam(76561198144145654),
        RemoteId::Steam(7),
        RemoteId::Steam(70),
        RemoteId::Steam(8),
        RemoteId::Xbox(2535405290807394),
        RemoteId::QQ(12345),
        RemoteId::SplitScreen(1),
        RemoteId::Epic("2ac7e5ec8b9b4c3f9a4f1c2d3e4f5a6b".to_owned()),
        RemoteId::Epic("2ac7".to_owned()),
        RemoteId::Epic(String::new()),
        RemoteId::Epic("with \"quote\" and \\ and ü".to_owned()),
        RemoteId::PlayStation(Ps4Id {
            online_id: 1234567890123456789,
            name: "short".to_owned(),
            unknown1: vec![0, 1, 2, 3],
        }),
        RemoteId::PlayStation(Ps4Id {
            online_id: 1,
            // Long enough to spill past the inline buffer.
            name: "a-very-long-playstation-name-".repeat(8),
            unknown1: vec![255; 24],
        }),
        RemoteId::PsyNet(PsyNetId {
            online_id: 9876543210,
            unknown1: vec![1, 2, 3],
        }),
        RemoteId::Switch(SwitchId {
            online_id: 42,
            unknown1: vec![9; 16],
        }),
    ]
}

#[test]
fn debug_key_orders_remote_ids_like_their_debug_strings() {
    let ids = sample_ids();
    for a in &ids {
        for b in &ids {
            assert_eq!(cmp_debug(a, b), string_cmp(a, b), "{a:?} vs {b:?}");
        }
    }
}

#[test]
fn debug_key_sorts_like_formatted_keys() {
    let mut by_string = sample_ids();
    by_string.sort_by_cached_key(|id| format!("{id:?}"));
    let mut by_key = sample_ids();
    by_key.sort_by_cached_key(DebugKey::of);
    assert_eq!(by_key, by_string);
}

#[test]
fn debug_key_spills_long_text_intact() {
    let long = "x".repeat(INLINE_CAPACITY * 3);
    let key = DebugKey::of(&long);
    assert_eq!(key.as_bytes(), format!("{long:?}").as_bytes());
}

/// Ids whose `Debug` text exercises every branch of `cmp_player_ids`.
fn player_ids() -> Vec<RemoteId> {
    let mut ids = sample_ids();
    let numbers = [
        0,
        1,
        9,
        10,
        11,
        99,
        100,
        101,
        12_345,
        1_234_567_890,
        76_561_197_960_287_930,
        76_561_198_980_777_579,
        u64::from(u32::MAX),
        u64::MAX,
    ];
    for &number in &numbers {
        ids.push(RemoteId::Steam(number));
        ids.push(RemoteId::Xbox(number));
        ids.push(RemoteId::QQ(number));
        if let Ok(small) = u32::try_from(number) {
            ids.push(RemoteId::SplitScreen(small));
        }
    }
    for epic in [
        "",
        "a",
        "ab",
        "abc",
        "B",
        "0f3c",
        "0f3c9",
        "dash-ed",
        "dot.ted",
        "under_score",
        "~tilde",
        "has space",
        "bang!",
        "quote\"",
        "back\\slash",
        "tab\t",
        "nul\0",
        "ünïcödé",
        "e\u{301}",
    ] {
        ids.push(RemoteId::Epic(epic.to_owned()));
    }
    for online_id in [0, 1, 10, 9, u64::MAX] {
        for unknown1 in [vec![], vec![1], vec![12], vec![1, 2], vec![2]] {
            for name in ["", "a", "ab", "B", "under_score", "has space", "quote\""] {
                ids.push(RemoteId::PlayStation(Ps4Id {
                    online_id,
                    name: name.to_owned(),
                    unknown1: unknown1.clone(),
                }));
            }
            ids.push(RemoteId::Switch(SwitchId {
                online_id,
                unknown1: unknown1.clone(),
            }));
            ids.push(RemoteId::PsyNet(PsyNetId {
                online_id,
                unknown1,
            }));
        }
    }
    ids
}

#[test]
fn cmp_player_ids_matches_debug_string_order() {
    let ids = player_ids();
    for a in &ids {
        for b in &ids {
            assert_eq!(cmp_player_ids(a, b), string_cmp(a, b), "{a:?} vs {b:?}");
        }
    }
}
