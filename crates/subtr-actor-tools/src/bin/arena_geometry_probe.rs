use anyhow::{Context, Result};
use clap::Parser;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use subtr_actor::{
    ArenaExtent, ArenaGeometry, ArenaGeometryEstimate, BallFrame, PlayerFrame, ReplayData,
    ReplayDataCollector, estimate_arena_geometry, vec_to_glam,
};

/// Prints the arena geometry estimated from each replay as one JSON line.
#[derive(Debug, Parser)]
struct Args {
    #[arg(required = true)]
    replay_paths: Vec<PathBuf>,
    /// Also write subsampled car and ball positions, for plotting the arena.
    #[arg(long)]
    dump_positions: Option<PathBuf>,
    #[arg(long, default_value_t = 6000)]
    max_dumped_positions: usize,
}

fn extent_json(extent: Option<ArenaExtent>) -> Value {
    extent.map_or(Value::Null, |extent| {
        json!({
            "value": extent.value,
            "evidence": format!("{:?}", extent.evidence),
            "samples": extent.samples,
        })
    })
}

fn estimate_json(estimate: &ArenaGeometryEstimate) -> Value {
    json!({
        "is_standard_soccar": estimate.is_standard_soccar(),
        "floor_z": extent_json(estimate.floor_z),
        "ceiling_z": extent_json(estimate.ceiling_z),
        "side_wall_x": extent_json(estimate.side_wall_x),
        "back_wall_y": extent_json(estimate.back_wall_y),
        "corner_wall_offset": extent_json(estimate.corner_wall_offset),
        "ball_radius": estimate.ball_radius,
        "goal_style": estimate.goal_style.map(|style| format!("{style:?}")),
        "goal_mouth": estimate.goal_mouth.map(|mouth| json!({
            "half_width_x": mouth.half_width_x,
            "height_z": mouth.height_z,
            "samples": mouth.samples,
        })),
        "goals": estimate.goals.iter().map(|goal| json!({
            "scoring_team_is_team_0": goal.scoring_team_is_team_0,
            "ball_position": goal.ball_position.to_array(),
        })).collect::<Vec<_>>(),
        "planes": estimate.planes.iter().map(|plane| json!({
            "normal": plane.normal.to_array(),
            "offset": plane.offset,
            "samples": plane.samples,
        })).collect::<Vec<_>>(),
        "car_contact_samples": estimate.car_contact_samples,
        "ball_bounce_samples": estimate.ball_bounce_samples,
    })
}

fn subsample(points: Vec<[f32; 3]>, limit: usize) -> Vec<[f32; 3]> {
    let stride = (points.len() / limit.max(1)).max(1);
    points.into_iter().step_by(stride).collect()
}

fn positions_json(data: &ReplayData, limit: usize) -> Value {
    let cars = data
        .frame_data
        .players
        .iter()
        .flat_map(|(_, player)| player.frames())
        .filter_map(|frame| match frame {
            PlayerFrame::Data { rigid_body, .. } => {
                Some(vec_to_glam(&rigid_body.location).to_array())
            }
            PlayerFrame::Empty => None,
        })
        .collect();
    let ball = data
        .frame_data
        .ball_data
        .frames()
        .iter()
        .filter_map(|frame| match frame {
            BallFrame::Data { rigid_body } => Some(vec_to_glam(&rigid_body.location).to_array()),
            BallFrame::Empty => None,
        })
        .collect();
    json!({ "cars": subsample(cars, limit), "ball": subsample(ball, limit) })
}

fn probe(path: &Path, args: &Args) -> Result<(Value, Value)> {
    let bytes = std::fs::read(path).with_context(|| format!("reading {}", path.display()))?;
    let replay = boxcars::ParserBuilder::new(&bytes[..])
        .must_parse_network_data()
        .on_error_check_crc()
        .parse()
        .with_context(|| format!("parsing {}", path.display()))?;
    let map_name = replay
        .properties
        .iter()
        .find(|(key, _)| key == "MapName")
        .and_then(|(_, value)| value.as_string());
    let data = ReplayDataCollector::new()
        .get_replay_data(&replay)
        .map_err(|error| anyhow::anyhow!("collecting {}: {error:?}", path.display()))?;

    let estimate = estimate_arena_geometry(&data);
    let known = map_name.and_then(ArenaGeometry::for_map_name);
    let mut report = estimate_json(&estimate);
    report["replay"] = json!(path.display().to_string());
    report["map_name"] = json!(map_name);
    report["known_arena"] = json!(known);
    report["measured_arena"] = json!(estimate.refine(ArenaGeometry::STANDARD_SOCCAR));
    let mut positions = positions_json(&data, args.max_dumped_positions);
    positions["map_name"] = json!(map_name);
    Ok((report, positions))
}

fn main() -> Result<()> {
    let args = Args::parse();
    let mut dumps = Vec::new();
    for path in &args.replay_paths {
        match probe(path, &args) {
            Ok((report, positions)) => {
                println!("{report}");
                dumps.push(json!({ "estimate": report, "positions": positions }));
            }
            Err(error) => eprintln!("{error:#}"),
        }
    }
    if let Some(path) = &args.dump_positions {
        std::fs::write(path, serde_json::to_string(&dumps)?)?;
    }
    Ok(())
}
