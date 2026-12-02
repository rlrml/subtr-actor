//! Export physics-canonicalized (left/right-mirrored) dodge features as JSONL
//! for labeling, threshold calibration, and tiny-model training.
//!
//! Each line represents one `DodgeEvent` with left/right sign symmetry folded
//! out (`abs(tq_x)`, `abs(onset_roll_rate)`, `abs(local_right_component)`,
//! while preserving `roll_direction_sign` for diagnostics).

use std::collections::HashMap;
use std::io::{self, BufWriter, Write};

use anyhow::Context;
use clap::Parser;
use serde::Serialize;
use subtr_actor::{
    DodgeEvent, DodgeMechanicKind, EventPayload, PlayerId, ReplayMeta, SpeedFlipEvent,
    SpeedFlipQuality, StatsTimelineCollector,
};

#[derive(Debug, Parser)]
#[command(
    about = "Export left/right-canonicalized dodge physics features as JSONL for calibration and ML."
)]
struct Args {
    /// One or more replay files to process.
    #[arg(required = true)]
    replays: Vec<String>,
    /// Optional dataset label attached to every emitted dodge row (e.g.
    /// `speed_flip_drill`, `confounder_none`, `ranked_match`).
    #[arg(long)]
    label: Option<String>,
    /// Optional player name substring filter (case-insensitive).
    #[arg(long)]
    player: Option<String>,
}

#[derive(Debug, Serialize)]
struct CanonicalDodgeRecord {
    replay: String,
    label: Option<String>,
    player: String,
    is_team_0: bool,
    frame: usize,
    time: f32,
    clock_seconds: f32,
    mechanic_kind: Option<DodgeMechanicKind>,
    current_speed_flip: bool,
    current_speed_flip_confidence: Option<f32>,
    speed_flip_quality: Option<SpeedFlipQuality>,
    has_dodge_torque: bool,
    roll_direction_sign: f32,
    abs_torque_x: Option<f32>,
    torque_y: Option<f32>,
    torque_horizontal_magnitude: Option<f32>,
    forward_diagonal_score: Option<f32>,
    torque_pitch_angle_degrees: Option<f32>,
    stick_angle_off_forward_degrees: Option<f32>,
    first_jump_to_dodge_seconds: Option<f32>,
    pre_turn_angle_degrees: Option<f32>,
    mean_pitch_cancel: Option<f32>,
    late_pitch_cancel: Option<f32>,
    cancel_duration_seconds: Option<f32>,
    cancel_onset_seconds: Option<f32>,
    subframe_cancel_onset_seconds: Option<f32>,
    twin_forward_divergence_degrees: Option<f32>,
    twin_orientation_divergence_degrees: Option<f32>,
    uncancelled_twin_forward_error_degrees: Option<f32>,
    cancelled_twin_forward_error_degrees: Option<f32>,
    twin_cancel_preference: Option<f32>,
    onset_pitch_axis_angle_degrees: Option<f32>,
    mid_pitch_axis_angle_degrees: Option<f32>,
    roll_axis_convergence_degrees: Option<f32>,
    air_control_yaw_activity_rad_per_sec: Option<f32>,
    integrated_roll_degrees: Option<f32>,
    roll_axis_dominance: Option<f32>,
    max_forward_z: Option<f32>,
    min_travel_alignment: Option<f32>,
    ground_launch: Option<bool>,
    start_z: Option<f32>,
    max_height_during_dodge: Option<f32>,
    early_landing_seconds: Option<f32>,
    start_speed: Option<f32>,
    max_speed: Option<f32>,
    forward_speed_gain: Option<f32>,
    onset_pitch_rate: Option<f32>,
    abs_onset_roll_rate: Option<f32>,
    abs_onset_yaw_rate: Option<f32>,
    min_forward_z: Option<f32>,
    max_forward_deviation_degrees: Option<f32>,
    max_up_deviation_degrees: Option<f32>,
    min_up_z: Option<f32>,
    impulse_local_forward: Option<f32>,
    abs_impulse_local_right: Option<f32>,
    impulse_local_up: Option<f32>,
    impulse_horizontal_magnitude: Option<f32>,
    boost_sample_count: Option<u32>,
}

fn main() -> anyhow::Result<()> {
    let args = Args::parse();
    let player_filter = args.player.as_ref().map(|name| name.to_lowercase());
    let stdout = io::stdout();
    let mut writer = BufWriter::new(stdout.lock());
    let mut total_rows = 0usize;

    for replay_path in &args.replays {
        let parsed = parse_replay(replay_path)?;
        let timeline = StatsTimelineCollector::new()
            .get_legacy_replay_stats_timeline(&parsed)
            .map_err(|error| {
                anyhow::anyhow!("failed to build stats timeline for {replay_path}: {error:?}")
            })?;
        let names = player_name_map(&timeline.replay_meta);
        let clock_zero = timeline
            .frames
            .first()
            .map(|frame| frame.time)
            .unwrap_or(0.0);

        let mut speed_flips: Vec<&SpeedFlipEvent> = Vec::new();
        let mut dodges: Vec<&DodgeEvent> = Vec::new();
        for event in &timeline.events.events {
            match &event.payload {
                EventPayload::SpeedFlip(event) => speed_flips.push(event),
                EventPayload::Dodge(event) => dodges.push(event),
                _ => {}
            }
        }

        for dodge in dodges {
            let name = player_name(&names, &dodge.player);
            if let Some(filter) = &player_filter
                && !name.to_lowercase().contains(filter)
            {
                continue;
            }
            let sf = speed_flips.iter().copied().find(|event| {
                event.player == dodge.player && (event.time - dodge.time).abs() <= 0.15
            });

            let (abs_torque_x, torque_y, torque_horizontal_magnitude, roll_direction_sign) =
                match dodge.dodge_torque {
                    Some([x, y, _]) => (
                        Some(x.abs()),
                        Some(y),
                        Some((x * x + y * y).sqrt()),
                        if x.abs() > f32::EPSILON {
                            x.signum()
                        } else {
                            0.0
                        },
                    ),
                    None => (
                        None,
                        None,
                        None,
                        dodge
                            .dodge_rotation
                            .as_ref()
                            .map_or(0.0, |r| r.onset_roll_rate.signum()),
                    ),
                };

            let p = dodge.dodge_physics.as_ref();
            let r = dodge.dodge_rotation.as_ref();
            let imp = dodge.dodge_impulse.as_ref();

            let record = CanonicalDodgeRecord {
                replay: replay_path.clone(),
                label: args.label.clone(),
                player: name,
                is_team_0: dodge.is_team_0,
                frame: dodge.frame,
                time: dodge.time,
                clock_seconds: (dodge.time - clock_zero).max(0.0),
                mechanic_kind: p.map(|physics| physics.mechanic_kind),
                current_speed_flip: sf.is_some(),
                current_speed_flip_confidence: sf.map(|event| event.confidence),
                speed_flip_quality: sf.and_then(|event| event.quality.clone()),
                has_dodge_torque: dodge.dodge_torque.is_some(),
                roll_direction_sign,
                abs_torque_x,
                torque_y,
                torque_horizontal_magnitude,
                forward_diagonal_score: p.and_then(|physics| physics.forward_diagonal_score),
                torque_pitch_angle_degrees: p
                    .and_then(|physics| physics.torque_pitch_angle_degrees),
                stick_angle_off_forward_degrees: p
                    .and_then(|physics| physics.stick_angle_off_forward_degrees),
                first_jump_to_dodge_seconds: p
                    .and_then(|physics| physics.first_jump_to_dodge_seconds),
                pre_turn_angle_degrees: p.map(|physics| physics.pre_turn_angle_degrees),
                mean_pitch_cancel: p.map(|physics| physics.mean_pitch_cancel),
                late_pitch_cancel: p.map(|physics| physics.late_pitch_cancel),
                cancel_duration_seconds: p.map(|physics| physics.cancel_duration_seconds),
                cancel_onset_seconds: p.and_then(|physics| physics.cancel_onset_seconds),
                subframe_cancel_onset_seconds: p
                    .and_then(|physics| physics.subframe_cancel_onset_seconds),
                twin_forward_divergence_degrees: p
                    .map(|physics| physics.twin_forward_divergence_degrees),
                twin_orientation_divergence_degrees: p
                    .map(|physics| physics.twin_orientation_divergence_degrees),
                uncancelled_twin_forward_error_degrees: p
                    .map(|physics| physics.uncancelled_twin_forward_error_degrees),
                cancelled_twin_forward_error_degrees: p
                    .map(|physics| physics.cancelled_twin_forward_error_degrees),
                twin_cancel_preference: p.map(|physics| physics.twin_cancel_preference),
                onset_pitch_axis_angle_degrees: p
                    .map(|physics| physics.onset_pitch_axis_angle_degrees),
                mid_pitch_axis_angle_degrees: p.map(|physics| physics.mid_pitch_axis_angle_degrees),
                roll_axis_convergence_degrees: p
                    .map(|physics| physics.roll_axis_convergence_degrees),
                air_control_yaw_activity_rad_per_sec: p
                    .map(|physics| physics.air_control_yaw_activity_rad_per_sec),
                integrated_roll_degrees: p.map(|physics| physics.integrated_roll_degrees),
                roll_axis_dominance: p.map(|physics| physics.roll_axis_dominance),
                max_forward_z: p.map(|physics| physics.max_forward_z),
                min_travel_alignment: p.map(|physics| physics.min_travel_alignment),
                ground_launch: p.map(|physics| physics.ground_launch),
                start_z: p.map(|physics| physics.start_position[2]),
                max_height_during_dodge: p.map(|physics| physics.max_height_during_dodge),
                early_landing_seconds: p.and_then(|physics| physics.early_landing_seconds),
                start_speed: p.map(|physics| physics.start_speed),
                max_speed: p.map(|physics| physics.max_speed),
                forward_speed_gain: p.map(|physics| physics.forward_speed_gain),
                onset_pitch_rate: r.map(|rot| rot.onset_pitch_rate),
                abs_onset_roll_rate: r.map(|rot| rot.onset_roll_rate.abs()),
                abs_onset_yaw_rate: r.map(|rot| rot.onset_yaw_rate.abs()),
                min_forward_z: r.map(|rot| rot.min_forward_z),
                max_forward_deviation_degrees: r.map(|rot| rot.max_forward_deviation_degrees),
                max_up_deviation_degrees: r.map(|rot| rot.max_up_deviation_degrees),
                min_up_z: r.map(|rot| rot.min_up_z),
                impulse_local_forward: imp.map(|i| i.local_forward_component),
                abs_impulse_local_right: imp.map(|i| i.local_right_component.abs()),
                impulse_local_up: imp.map(|i| i.local_up_component),
                impulse_horizontal_magnitude: imp.map(|i| i.estimated_horizontal_impulse_magnitude),
                boost_sample_count: imp.map(|i| i.boost_sample_count),
            };

            serde_json::to_writer(&mut writer, &record)?;
            writer.write_all(b"\n")?;
            total_rows += 1;
        }
    }

    writer.flush()?;
    eprintln!("wrote {total_rows} canonical dodge records");
    Ok(())
}

fn parse_replay(path: &str) -> anyhow::Result<boxcars::Replay> {
    let data = std::fs::read(path).with_context(|| format!("reading replay {path}"))?;
    boxcars::ParserBuilder::new(&data[..])
        .always_check_crc()
        .must_parse_network_data()
        .parse()
        .with_context(|| format!("parsing replay {path}"))
}

fn player_name_map(meta: &ReplayMeta) -> HashMap<String, String> {
    meta.team_zero
        .iter()
        .chain(meta.team_one.iter())
        .map(|player| (player_id_string(&player.remote_id), player.name.clone()))
        .collect()
}

fn player_name(names: &HashMap<String, String>, player_id: &PlayerId) -> String {
    names
        .get(&player_id_string(player_id))
        .cloned()
        .unwrap_or_else(|| player_id_string(player_id))
}

fn player_id_string(player_id: &PlayerId) -> String {
    format!("{player_id:?}")
}
