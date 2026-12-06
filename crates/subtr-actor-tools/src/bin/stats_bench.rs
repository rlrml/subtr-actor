//! Time the stats pipeline on a set of replays and optionally dump its output
//! for before/after parity checks.
//!
//! Modes:
//! - `final`: `StatsCollector::get_stats` (all modules, final totals only)
//! - `timeline`: `StatsTimelineEventCollector` (compact event timeline)
//! - `snapshots`: `StatsCollector::get_snapshot_data` (all modules, per-frame
//!   snapshots)
//! - `samples`: `StatsCollector::get_sampled_data` on the same sampling grid,
//!   reading typed stats at each sample instead of building JSON. Its dump
//!   rebuilds the snapshot frames, so it must equal the `snapshots` dump.
//!
//! Usage:
//! `cargo run --release -p subtr-actor-tools --bin stats_bench -- \
//!     --mode snapshots --repeat 3 --dump-dir /tmp/dumps a.replay b.replay`
//!
//! Reported times cover collection only, not JSON serialization.
//! With `--dump-dir`, each replay's output from the last repetition is written
//! as `<replay stem>.<mode>.json`. Outputs are deterministic, so two builds can
//! be compared with `cmp`/`diff`.

// SubtrActorError is large; boxing it is out of scope for a diagnostics tool.
#![allow(clippy::result_large_err)]

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use clap::{Parser, ValueEnum};
use serde::Serialize;
use subtr_actor::{
    StatsCollector, StatsFrameResolution, StatsSampleKind, StatsTimelineEventCollector,
};

#[derive(Copy, Clone, Debug, PartialEq, Eq, ValueEnum)]
enum Mode {
    Final,
    Timeline,
    Snapshots,
    Samples,
}

impl Mode {
    fn label(self) -> &'static str {
        match self {
            Mode::Final => "final",
            Mode::Timeline => "timeline",
            Mode::Snapshots => "snapshots",
            Mode::Samples => "samples",
        }
    }
}

#[derive(Parser, Debug)]
#[command(about = "Time the stats pipeline and dump its output for parity checks")]
struct Args {
    /// Which pipeline to run. May be given more than once.
    #[arg(long, value_enum, default_values_t = [Mode::Final, Mode::Timeline, Mode::Snapshots, Mode::Samples])]
    mode: Vec<Mode>,

    /// Runs per replay and mode; the minimum time is reported.
    #[arg(long, default_value_t = 1)]
    repeat: usize,

    /// Snapshot sampling step in seconds (`snapshots` mode). Every frame if unset.
    #[arg(long)]
    step_seconds: Option<f32>,

    /// Directory to write each replay's output to, as JSON.
    #[arg(long)]
    dump_dir: Option<PathBuf>,

    /// Replay files.
    #[arg(required = true)]
    replays: Vec<PathBuf>,
}

fn parse_replay(path: &Path) -> Result<boxcars::Replay> {
    let data = std::fs::read(path).with_context(|| format!("reading {}", path.display()))?;
    boxcars::ParserBuilder::new(&data)
        .must_parse_network_data()
        .on_error_check_crc()
        .parse()
        .with_context(|| format!("parsing {}", path.display()))
}

fn to_json<T: Serialize>(value: &T) -> Result<Vec<u8>> {
    Ok(serde_json::to_vec(value)?)
}

/// Runs one mode once. Returns the time spent collecting (excluding JSON
/// serialization) and, if `serialize` is set, the serialized output and any
/// extra output (`samples` writes its events and summary separately).
fn run_mode(
    mode: Mode,
    replay: &boxcars::Replay,
    step_seconds: Option<f32>,
    serialize: bool,
) -> Result<(Duration, Vec<u8>, Option<Vec<u8>>)> {
    let resolution = match step_seconds {
        Some(seconds) => StatsFrameResolution::TimeStep { seconds },
        None => StatsFrameResolution::EveryFrame,
    };
    let start = Instant::now();
    macro_rules! timed {
        ($value:expr) => {{
            let value = $value.map_err(|e| anyhow::anyhow!("{e:?}"))?;
            let elapsed = start.elapsed();
            let output = if serialize {
                to_json(&value)?
            } else {
                Vec::new()
            };
            Ok((elapsed, output, None))
        }};
    }
    match mode {
        Mode::Final => timed!(StatsCollector::new().get_stats(replay)),
        Mode::Timeline => {
            timed!(StatsTimelineEventCollector::new().get_replay_stats_timeline_scaffold(replay))
        }
        Mode::Snapshots => timed!(
            StatsCollector::new()
                .with_frame_resolution(resolution)
                .get_snapshot_data(replay)
        ),
        Mode::Samples if serialize => {
            // Rebuild the snapshot frames, for parity with `snapshots`.
            let mut frames = Vec::new();
            let data = StatsCollector::new()
                .with_frame_resolution(resolution)
                .get_sampled_data(replay, |sample| {
                    let frame = sample.snapshot_frame()?;
                    if sample.kind == StatsSampleKind::FinalReplacesPrevious {
                        frames.pop();
                    }
                    frames.push(frame);
                    Ok(())
                })
                .map_err(|e| anyhow::anyhow!("{e:?}"))?;
            let elapsed = start.elapsed();
            // Events and summary, for parity with the `timeline` dump.
            // Serialized directly (not via `json!`), so floats keep their f32 text.
            #[derive(Serialize)]
            struct SummaryDump<'a> {
                events: &'a subtr_actor::ReplayStatsTimelineEvents,
                #[serde(flatten)]
                summary: &'a subtr_actor::ReplayStatsSummary,
            }
            let summary = to_json(&SummaryDump {
                events: &data.events,
                summary: &data.summary,
            })?;
            let captured = data.into_captured_data(frames);
            Ok((elapsed, to_json(&captured)?, Some(summary)))
        }
        Mode::Samples => {
            // A light typed read per sample, like a consumer copying totals.
            let mut boost_used = 0.0_f64;
            timed!(
                StatsCollector::new()
                    .with_frame_resolution(resolution)
                    .get_sampled_data(replay, |sample| {
                        for stats in sample.projection()?.boost.player_stats().values() {
                            boost_used += f64::from(stats.amount_used);
                        }
                        Ok(())
                    })
                    .inspect(|_| {
                        std::hint::black_box(boost_used);
                    })
            )
        }
    }
}

fn main() -> Result<()> {
    let args = Args::parse();
    if let Some(dir) = &args.dump_dir {
        std::fs::create_dir_all(dir)?;
    }

    println!(
        "{:<40} {:>10} {:>8} {:>10} {:>12} {:>12}",
        "replay", "mode", "frames", "decode_s", "process_s", "frames/s"
    );
    for path in &args.replays {
        let decode_start = Instant::now();
        let replay = parse_replay(path)?;
        let decode = decode_start.elapsed();
        let frames = replay
            .network_frames
            .as_ref()
            .map_or(0, |network| network.frames.len());
        let stem = path
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();

        for &mode in &args.mode {
            let repeat = args.repeat.max(1);
            let mut best = Duration::MAX;
            let mut output = Vec::new();
            let mut extra = None;
            for run in 0..repeat {
                let serialize = args.dump_dir.is_some() && run + 1 == repeat;
                let (elapsed, run_output, run_extra) =
                    run_mode(mode, &replay, args.step_seconds, serialize)?;
                best = best.min(elapsed);
                output = run_output;
                extra = run_extra;
            }
            let seconds = best.as_secs_f64();
            println!(
                "{:<40} {:>10} {:>8} {:>10.3} {:>12.3} {:>12.0}",
                stem,
                mode.label(),
                frames,
                decode.as_secs_f64(),
                seconds,
                frames as f64 / seconds
            );
            if let Some(dir) = &args.dump_dir {
                std::fs::write(dir.join(format!("{stem}.{}.json", mode.label())), &output)?;
                if let Some(extra) = &extra {
                    let name = format!("{stem}.{}-summary.json", mode.label());
                    std::fs::write(dir.join(name), extra)?;
                }
            }
        }
    }
    Ok(())
}
