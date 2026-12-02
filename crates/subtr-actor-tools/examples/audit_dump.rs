//! Dumps a replay's stats-timeline events and per-frame ball and car state.
//! Usage: audit_dump <replay-or-clip.json> <out-dir> [--until SECONDS]
//!
//! Writes `events.json`, `players.jsonl` and `frames.jsonl` in the layout of
//! `bakkesmod/dev/dump-capture.cpp`, with player indices into `players.jsonl`.
use std::io::Write;

use anyhow::Context;
use serde_json::json;
use subtr_actor::{BallFrame, PlayerFrame, ReplayDataCollector, StatsTimelineEventCollector};

fn body(rigid_body: &boxcars::RigidBody) -> serde_json::Value {
    let v = |v: Option<boxcars::Vector3f>| v.map(|v| [v.x, v.y, v.z]).unwrap_or([0.0; 3]);
    let r = rigid_body.rotation;
    json!({
        "loc": [rigid_body.location.x, rigid_body.location.y, rigid_body.location.z],
        "rot": [r.x, r.y, r.z, r.w],
        "vel": v(rigid_body.linear_velocity),
        "angvel": v(rigid_body.angular_velocity),
    })
}

fn main() -> anyhow::Result<()> {
    let mut args = std::env::args().skip(1);
    let path = args.next().expect("replay path");
    let out_dir = std::path::PathBuf::from(args.next().expect("output directory"));
    let until = match args.next().as_deref() {
        Some("--until") => {
            let time: f32 = args.next().context("missing --until time")?.parse()?;
            anyhow::ensure!(time.is_finite() && time >= 0.0, "invalid end time");
            Some(time)
        }
        None => None,
        Some(arg) => anyhow::bail!("unknown argument {arg}"),
    };
    anyhow::ensure!(args.next().is_none(), "unexpected trailing argument");
    std::fs::create_dir_all(&out_dir)?;
    let bytes = std::fs::read(&path)?;
    let mut replay = if path.ends_with(".json") {
        subtr_actor::ReplayClip::from_json(std::str::from_utf8(&bytes)?)?.to_replay()
    } else {
        boxcars::ParserBuilder::new(&bytes)
            .must_parse_network_data()
            .on_error_check_crc()
            .parse()?
    };
    if let Some(time) = until {
        let frames = &mut replay
            .network_frames
            .as_mut()
            .context("missing network frames")?
            .frames;
        frames.truncate(frames.partition_point(|frame| frame.time <= time));
    }
    let timeline = StatsTimelineEventCollector::new()
        .get_replay_stats_timeline_scaffold(&replay)
        .map_err(|error| anyhow::anyhow!("{error:?}"))?;
    std::fs::write(
        out_dir.join("events.json"),
        serde_json::to_vec(&timeline.events)?,
    )?;
    let data = ReplayDataCollector::new()
        .get_replay_data(&replay)
        .map_err(|error| anyhow::anyhow!("{error:?}"))?;

    let mut players =
        std::io::BufWriter::new(std::fs::File::create(out_dir.join("players.jsonl"))?);
    let player_ids: Vec<_> = data.frame_data.players.iter().map(|(id, _)| id).collect();
    for (index, (id, player)) in data.frame_data.players.iter().enumerate() {
        let (name, team0) = player
            .frames()
            .iter()
            .find_map(|frame| match frame {
                PlayerFrame::Data {
                    player_name,
                    is_team_0,
                    ..
                } => Some((player_name.clone(), *is_team_0)),
                PlayerFrame::Empty => None,
            })
            .unwrap_or((None, None));
        writeln!(
            players,
            "{}",
            json!({"frame": 0, "index": index, "team0": team0.map(u8::from),
                   "name": name, "id": id})
        )?;
    }

    let index_of = |id: &Option<subtr_actor::PlayerId>| {
        id.as_ref()
            .and_then(|id| player_ids.iter().position(|known| *known == id))
            .map_or(-1, |index| index as i64)
    };
    let mut frames = std::io::BufWriter::new(std::fs::File::create(out_dir.join("frames.jsonl"))?);
    for (frame, metadata) in data.frame_data.metadata_frames.iter().enumerate() {
        let ball = match data.frame_data.ball_data.frames().get(frame) {
            Some(BallFrame::Data { rigid_body }) => Some(body(rigid_body)),
            _ => None,
        };
        let players: Vec<_> = data
            .frame_data
            .players
            .iter()
            .enumerate()
            .filter_map(|(index, (_, player))| match player.frames().get(frame) {
                Some(PlayerFrame::Data {
                    rigid_body,
                    boost_amount,
                    boost_active,
                    powerslide_active,
                    jump_active,
                    double_jump_active,
                    dodge_active,
                    is_team_0,
                    ..
                }) => {
                    let mut value = body(rigid_body);
                    let object = value.as_object_mut().expect("object");
                    object.insert("index".into(), json!(index));
                    object.insert("team0".into(), json!(is_team_0.map(u8::from).unwrap_or(0)));
                    object.insert("boost".into(), json!(boost_amount));
                    object.insert("boosting".into(), json!(u8::from(*boost_active)));
                    object.insert("jump".into(), json!(u8::from(*jump_active)));
                    object.insert("double_jump".into(), json!(u8::from(*double_jump_active)));
                    object.insert("dodge".into(), json!(u8::from(*dodge_active)));
                    object.insert("powerslide".into(), json!(u8::from(*powerslide_active)));
                    Some(value)
                }
                _ => None,
            })
            .collect();
        let touches: Vec<_> = data
            .touch_events
            .iter()
            .filter(|touch| touch.frame == frame)
            .map(|touch| {
                json!({"frame": touch.frame, "time": touch.time,
                       "player": index_of(&touch.player),
                       "team0": u8::from(touch.team_is_team_0)})
            })
            .collect();
        let dodge_refreshes: Vec<_> = data
            .dodge_refreshed_events
            .iter()
            .filter(|event| event.frame == frame)
            .map(|event| {
                json!({"frame": event.frame, "time": event.time,
                       "player": index_of(&Some(event.player.clone())),
                       "counter": event.counter_value})
            })
            .collect();
        let mut value = json!({
            "frame": frame,
            "time": metadata.time,
            "seconds_remaining": metadata.seconds_remaining,
            "game_state": metadata.replicated_game_state_name,
            "players": players,
            "touches": touches,
            "dodge_refreshes": dodge_refreshes,
            "goals": [],
            "stat_events": [],
            "demolishes": [],
        });
        if let Some(ball) = ball {
            value["ball"] = ball;
        }
        writeln!(frames, "{value}")?;
    }
    Ok(())
}
