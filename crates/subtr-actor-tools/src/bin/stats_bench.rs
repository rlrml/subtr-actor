//! Time the stats pipeline on a set of replays and optionally dump its output
//! for before/after parity checks.
//!
//! Modes:
//! - `final`: `StatsCollector::get_stats` (all modules, final totals only)
//! - `timeline`: `StatsTimelineEventCollector` (compact event timeline)
//! - `snapshots`: `StatsCollector::get_snapshot_data` (all modules, per-frame
//!   snapshots)
//! - `samples`: `StatsCollector::get_sampled_data` on the same sampling grid,
//!   reading typed stats at each sample instead of building JSON. When
//!   `--dump-dir` is set, a separate parity pass rebuilds the snapshot frames
//!   (without affecting reported timing), so its dump must equal the
//!   `snapshots` dump.
//!
//! Usage:
//! `cargo run --release -p subtr-actor-tools --bin stats_bench -- \
//!     --mode snapshots --repeat 3 --dump-dir /tmp/dumps a.replay b.replay`
//!
//! Reported times cover collection only, not JSON serialization.
//! With `--dump-dir`, each replay's output is written as
//! `<replay stem>.<mode>.json`.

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

    /// Sampling step in seconds (`timeline`, `snapshots`, and `samples` modes).
    /// Every frame if unset.
    #[arg(long)]
    step_seconds: Option<f32>,

    /// Optional comma-separated subset of builtin stats modules to evaluate
    /// (`final`, `snapshots`, and `samples` modes). Evaluates all default
    /// modules when omitted.
    #[arg(long, value_delimiter = ',')]
    modules: Option<Vec<String>>,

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

fn frame_resolution(step_seconds: Option<f32>) -> StatsFrameResolution {
    match step_seconds {
        Some(seconds) => StatsFrameResolution::TimeStep { seconds },
        None => StatsFrameResolution::EveryFrame,
    }
}

fn build_collector(modules: Option<&[String]>) -> Result<StatsCollector> {
    match modules {
        Some(module_names) => StatsCollector::with_builtin_module_names(module_names)
            .map_err(|e| anyhow::anyhow!("{e:?}")),
        None => Ok(StatsCollector::new()),
    }
}

/// Runs one timed collection pass. Returns the collection duration (excluding
/// JSON serialization) and, when `serialize` is set for modes whose primary
/// output is directly serializable, the serialized JSON bytes.
fn run_mode(
    mode: Mode,
    replay: &boxcars::Replay,
    resolution: StatsFrameResolution,
    modules: Option<&[String]>,
    serialize: bool,
) -> Result<(Duration, Option<Vec<u8>>)> {
    let start = Instant::now();
    macro_rules! timed {
        ($value:expr) => {{
            let value = $value.map_err(|e| anyhow::anyhow!("{e:?}"))?;
            let elapsed = start.elapsed();
            let output = if serialize {
                Some(to_json(&value)?)
            } else {
                None
            };
            Ok((elapsed, output))
        }};
    }
    match mode {
        Mode::Final => timed!(build_collector(modules)?.get_stats(replay)),
        Mode::Timeline => timed!(
            StatsTimelineEventCollector::new()
                .with_frame_resolution(resolution)
                .get_replay_stats_timeline_scaffold(replay)
        ),
        Mode::Snapshots => timed!(
            build_collector(modules)?
                .with_frame_resolution(resolution)
                .get_snapshot_data(replay)
        ),
        Mode::Samples => {
            // A light typed read per sample, like a consumer copying totals.
            let mut per_sample_boost_used = Vec::new();
            let data = build_collector(modules)?
                .with_frame_resolution(resolution)
                .get_sampled_data(replay, |sample| {
                    let mut sum = 0.0_f64;
                    for stats in sample.projection()?.boost.player_stats().values() {
                        sum += f64::from(stats.amount_used);
                    }
                    if sample.kind == StatsSampleKind::FinalReplacesPrevious {
                        per_sample_boost_used.pop();
                    }
                    per_sample_boost_used.push(sum);
                    Ok(())
                })
                .map_err(|e| anyhow::anyhow!("{e:?}"))?;
            std::hint::black_box((&per_sample_boost_used, &data.events, &data.summary));
            Ok((start.elapsed(), None))
        }
    }
}

/// Runs a separate parity dump pass for `Mode::Samples`, rebuilding the
/// snapshot frames and extracting the timeline summary without skewing the
/// timed typed-sampling benchmark.
fn dump_samples_parity(
    replay: &boxcars::Replay,
    resolution: StatsFrameResolution,
    modules: Option<&[String]>,
) -> Result<(Vec<u8>, Vec<u8>)> {
    let mut frames = Vec::new();
    let data = build_collector(modules)?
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
    let captured = data
        .into_captured_data(frames)
        .map_err(|e| anyhow::anyhow!("{e:?}"))?;
    Ok((to_json(&captured)?, summary))
}

fn main() -> Result<()> {
    let args = Args::parse();
    if let Some(dir) = &args.dump_dir {
        std::fs::create_dir_all(dir)?;
    }
    let resolution = frame_resolution(args.step_seconds);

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
            let mut output = None;
            for run in 0..repeat {
                let serialize =
                    args.dump_dir.is_some() && run + 1 == repeat && mode != Mode::Samples;
                let (elapsed, run_output) = run_mode(
                    mode,
                    &replay,
                    resolution,
                    args.modules.as_deref(),
                    serialize,
                )?;
                best = best.min(elapsed);
                if run_output.is_some() {
                    output = run_output;
                }
            }
            let seconds = best.as_secs_f64();
            let frames_per_second = if seconds > 0.0 {
                frames as f64 / seconds
            } else {
                0.0
            };
            println!(
                "{:<40} {:>10} {:>8} {:>10.3} {:>12.3} {:>12.0}",
                stem,
                mode.label(),
                frames,
                decode.as_secs_f64(),
                seconds,
                frames_per_second
            );
            if let Some(dir) = &args.dump_dir {
                if mode == Mode::Samples {
                    let (captured, summary) =
                        dump_samples_parity(&replay, resolution, args.modules.as_deref())?;
                    std::fs::write(dir.join(format!("{stem}.{}.json", mode.label())), &captured)?;
                    let name = format!("{stem}.{}-summary.json", mode.label());
                    std::fs::write(dir.join(name), &summary)?;
                } else if let Some(output) = &output {
                    std::fs::write(dir.join(format!("{stem}.{}.json", mode.label())), output)?;
                }
            }
        }
    }
    Ok(())
}
