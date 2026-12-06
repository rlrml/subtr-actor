//! Replay-level metadata: teams, players, and per-player identity/header
//! information extracted from a parsed replay.
//!
//! This is the descriptive context that accompanies frame data and feature
//! matrices — who played, on which team, and the header properties needed to
//! interpret the rest of the [model](crate::replay_model).

use crate::util::hash::HashMap;

use boxcars::{HeaderProp, RemoteId};

#[allow(clippy::ptr_arg)]
pub fn find_player_stats(
    player_id: &RemoteId,
    name: &String,
    all_player_stats: &Vec<Vec<(String, HeaderProp)>>,
) -> Result<HashMap<String, HeaderProp>, String> {
    Ok(find_player_stats_slice(player_id, name, all_player_stats)
        .ok_or_else(|| format!("Player not found {player_id:?} {all_player_stats:?}"))?
        .iter()
        .cloned()
        .collect())
}

pub(crate) fn find_player_stats_slice<'a>(
    player_id: &RemoteId,
    name: &str,
    all_player_stats: &'a [Vec<(String, HeaderProp)>],
) -> Option<&'a [(String, HeaderProp)]> {
    all_player_stats
        .iter()
        .find(|player_stats| matches_stats(player_id, name, player_stats))
        .map(Vec::as_slice)
}

fn matches_stats(player_id: &RemoteId, name: &str, props: &[(String, HeaderProp)]) -> bool {
    if platform_matches(player_id, props) != Ok(true) {
        return false;
    }
    match player_id {
        RemoteId::Epic(_) => name_matches(name, props),
        RemoteId::Steam(id) => online_id_matches(*id, props),
        RemoteId::Xbox(id) => online_id_matches(*id, props),
        RemoteId::PlayStation(ps4id) => online_id_matches(ps4id.online_id, props),
        RemoteId::PsyNet(psynet_id) => online_id_matches(psynet_id.online_id, props),
        RemoteId::Switch(switch_id) => online_id_matches(switch_id.online_id, props),
        _ => false,
    }
}

fn name_matches(name: &str, props: &[(String, HeaderProp)]) -> bool {
    if let Ok((_, HeaderProp::Str(stat_name))) = get_prop("Name", props) {
        name == stat_name
    } else {
        false
    }
}

fn online_id_matches(id: u64, props: &[(String, HeaderProp)]) -> bool {
    if let Ok((_, HeaderProp::QWord(props_id))) = get_prop("OnlineID", props) {
        id == *props_id
    } else {
        false
    }
}

fn platform_matches(player_id: &RemoteId, props: &[(String, HeaderProp)]) -> Result<bool, String> {
    if let (
        _,
        HeaderProp::Byte {
            kind: _,
            value: Some(value),
        },
    ) = get_prop("Platform", props)?
    {
        Ok(match (player_id, value.as_ref()) {
            (RemoteId::Steam(_), "OnlinePlatform_Steam") => true,
            (RemoteId::PlayStation(_), "OnlinePlatform_PS4") => true,
            (RemoteId::Epic(_), "OnlinePlatform_Epic") => true,
            (RemoteId::PsyNet(_), "OnlinePlatform_PS4") => true,
            (RemoteId::Xbox(_), "OnlinePlatform_Dingo") => true,
            (RemoteId::Switch(_), "OnlinePlatform_NNX" | "OnlinePlatform_Switch") => true,
            // TODO: There are still a few cases remaining.
            _ => false,
        })
    } else {
        Err(format!("Unexpected platform value {props:?}"))
    }
}

fn get_prop<'a>(
    prop: &str,
    props: &'a [(String, HeaderProp)],
) -> Result<&'a (String, HeaderProp), String> {
    props
        .iter()
        .find(|(attr, _)| attr == prop)
        .ok_or_else(|| format!("Couldn't find {prop} property"))
}

#[cfg(test)]
#[path = "replay_meta_tests.rs"]
mod tests;
