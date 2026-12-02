use std::collections::HashMap;
use std::path::PathBuf;

use anyhow::Context;
use clap::Parser;
use glam::Vec3;
use subtr_actor::{
    BumpEvent, Collector, EventPayload, FrameInput, LivePlayTracker, PlayerId, PlayerSample,
    ProcessorView, ReplayFrameInputBuilder, ReplayProcessor, StatsTimelineCollector, TimeAdvance,
    car_hitbox_pair_contact_gap, quat_to_glam, vec_to_glam,
};

const GRAVITY_Z: f32 = -650.0;

#[derive(Debug, Parser)]
struct Args {
    replay_paths: Vec<PathBuf>,
    #[arg(long)]
    verbose: bool,
    #[arg(long)]
    show_missed: bool,
}

struct FrameSnapshot {
    frame: usize,
    time: f32,
    dt: f32,
    is_live_play: bool,
    ball_pos: Option<Vec3>,
    players: Vec<PlayerSample>,
    demo_pairs: Vec<(PlayerId, PlayerId)>,
    touch_players: Vec<PlayerId>,
}

struct SnapshotCollector {
    builder: ReplayFrameInputBuilder,
    live_play: LivePlayTracker,
    snapshots: Vec<FrameSnapshot>,
    last_time: Option<f32>,
}

impl SnapshotCollector {
    fn new() -> Self {
        Self {
            builder: ReplayFrameInputBuilder::default(),
            live_play: LivePlayTracker::default(),
            snapshots: Vec::new(),
            last_time: None,
        }
    }
}

impl Collector for SnapshotCollector {
    fn process_frame(
        &mut self,
        processor: &dyn ProcessorView,
        _frame: &boxcars::Frame,
        frame_number: usize,
        current_time: f32,
    ) -> subtr_actor::SubtrActorResult<TimeAdvance> {
        let dt = self
            .last_time
            .map(|prev| (current_time - prev).max(0.0))
            .unwrap_or(0.0);
        self.last_time = Some(current_time);
        let input: FrameInput = self
            .builder
            .timeline(processor, frame_number, current_time, dt);
        let gameplay = input.gameplay_state();
        let events = input.frame_events_state();
        let live_play_state = self.live_play.state_parts(&gameplay, &events);
        let mut demo_pairs = Vec::new();
        for d in &events.demo_events {
            demo_pairs.push((d.attacker.clone(), d.victim.clone()));
        }
        for d in &events.active_demos {
            demo_pairs.push((d.attacker.clone(), d.victim.clone()));
        }
        let touch_players = events
            .touch_events
            .iter()
            .filter_map(|t| t.player.clone())
            .collect();
        self.snapshots.push(FrameSnapshot {
            frame: frame_number,
            time: current_time,
            dt,
            is_live_play: live_play_state.is_live_play,
            ball_pos: input.ball_frame_state().position(),
            players: input.player_frame_state().players.clone(),
            demo_pairs,
            touch_players,
        });
        Ok(TimeAdvance::NextFrame)
    }
}

fn vel(p: &PlayerSample) -> Vec3 {
    p.velocity().unwrap_or(Vec3::ZERO)
}

fn ang_vel_rad(p: &PlayerSample) -> Vec3 {
    let Some(rb) = &p.rigid_body else {
        return Vec3::ZERO;
    };
    let Some(av) = &rb.angular_velocity else {
        return Vec3::ZERO;
    };
    let v = vec_to_glam(av);
    if v.length() > 20.0 { v / 100.0 } else { v }
}

fn fwd(p: &PlayerSample) -> Vec3 {
    p.rigid_body
        .as_ref()
        .map(|rb| quat_to_glam(&rb.rotation) * Vec3::X)
        .unwrap_or(Vec3::X)
}

fn pos(p: &PlayerSample) -> Vec3 {
    p.position().unwrap_or(Vec3::ZERO)
}

fn dist_to_wall(p: Vec3) -> f32 {
    let dx = 4096.0 - p.x.abs();
    let dy = 5120.0 - p.y.abs();
    let dz_ceil = 2044.0 - p.z;
    dx.min(dy).min(dz_ceil)
}

fn find_player<'a>(snap: &'a FrameSnapshot, id: &PlayerId) -> Option<&'a PlayerSample> {
    snap.players.iter().find(|p| &p.player_id == id)
}

fn format_vec(v: Vec3) -> String {
    format!("({:5.0},{:5.0},{:4.0})", v.x, v.y, v.z)
}

fn pair_matches(a: &PlayerId, b: &PlayerId, p1: &PlayerId, p2: &PlayerId) -> bool {
    (a == p1 && b == p2) || (a == p2 && b == p1)
}

fn dump_window(
    snapshots: &[FrameSnapshot],
    center_idx: usize,
    a_id: &PlayerId,
    b_id: &PlayerId,
    names: &HashMap<PlayerId, String>,
) {
    let start = center_idx.saturating_sub(3);
    let end = (center_idx + 5).min(snapshots.len().saturating_sub(1));
    let a_name = names
        .get(a_id)
        .cloned()
        .unwrap_or_else(|| format!("{a_id:?}"));
    let b_name = names
        .get(b_id)
        .cloned()
        .unwrap_or_else(|| format!("{b_id:?}"));
    println!("  Window around idx={center_idx} (A={a_name}, B={b_name}):");
    for idx in start..=end {
        let s = &snapshots[idx];
        let pa = find_player(s, a_id);
        let pb = find_player(s, b_id);
        let marker = if idx == center_idx { ">>>" } else { "   " };
        if let (Some(pa), Some(pb)) = (pa, pb) {
            let gap = match (&pa.rigid_body, &pb.rigid_body) {
                (Some(ra), Some(rb)) => {
                    car_hitbox_pair_contact_gap(ra, pa.hitbox, rb, pb.hitbox).unwrap_or(9999.0)
                }
                _ => 9999.0,
            };
            let cdist = (pos(pa) - pos(pb)).length();
            let ball_a = s
                .ball_pos
                .map(|bp| (bp - pos(pa)).length())
                .unwrap_or(9999.0);
            let ball_b = s
                .ball_pos
                .map(|bp| (bp - pos(pb)).length())
                .unwrap_or(9999.0);
            let demo_here = s
                .demo_pairs
                .iter()
                .any(|(x, y)| pair_matches(x, y, a_id, b_id));
            let touch_a = s.touch_players.contains(a_id);
            let touch_b = s.touch_players.contains(b_id);
            let dv_a = if idx > 0 {
                find_player(&snapshots[idx - 1], a_id)
                    .map(|prev| {
                        let dv = vel(pa) - vel(prev);
                        dv - Vec3::new(0.0, 0.0, GRAVITY_Z * s.dt)
                    })
                    .unwrap_or(Vec3::ZERO)
            } else {
                Vec3::ZERO
            };
            let dv_b = if idx > 0 {
                find_player(&snapshots[idx - 1], b_id)
                    .map(|prev| {
                        let dv = vel(pb) - vel(prev);
                        dv - Vec3::new(0.0, 0.0, GRAVITY_Z * s.dt)
                    })
                    .unwrap_or(Vec3::ZERO)
            } else {
                Vec3::ZERO
            };
            let rel_ab = (pos(pb) - pos(pa)).normalize_or_zero();
            let fa_dot = fwd(pa).dot(rel_ab);
            let fb_dot = fwd(pb).dot(-rel_ab);
            println!(
                "  {marker} f={:5} t={:6.2} dt={:.3} gap={:5.1} cd={:5.1} | A:p={} v={} dv={:5.0}({:4.0}) w={:4.1} d={} b={} t={} f.n={:+.2} | B:p={} v={} dv={:5.0}({:4.0}) w={:4.1} d={} b={} t={} f.n={:+.2} | ball=({:4.0},{:4.0}) wall=({:4.0},{:4.0}) demo={}",
                s.frame,
                s.time,
                s.dt,
                gap,
                cdist,
                format_vec(pos(pa)),
                format_vec(vel(pa)),
                dv_a.length(),
                dv_a.z,
                ang_vel_rad(pa).length(),
                u8::from(pa.dodge_active),
                u8::from(pa.boost_active),
                u8::from(touch_a),
                fa_dot,
                format_vec(pos(pb)),
                format_vec(vel(pb)),
                dv_b.length(),
                dv_b.z,
                ang_vel_rad(pb).length(),
                u8::from(pb.dodge_active),
                u8::from(pb.boost_active),
                u8::from(touch_b),
                fb_dot,
                ball_a,
                ball_b,
                dist_to_wall(pos(pa)),
                dist_to_wall(pos(pb)),
                u8::from(demo_here),
            );
        } else {
            println!(
                "  {marker} f={:5} t={:6.2} (missing player: A={} B={})",
                s.frame,
                s.time,
                pa.is_some(),
                pb.is_some()
            );
        }
    }
}

fn main() -> anyhow::Result<()> {
    let args = Args::parse();
    for path in &args.replay_paths {
        let data = std::fs::read(path).with_context(|| format!("reading {}", path.display()))?;
        let replay = boxcars::ParserBuilder::new(&data[..])
            .must_parse_network_data()
            .on_error_check_crc()
            .parse()
            .map_err(|e| anyhow::anyhow!("parse error: {e:?}"))?;

        let timeline = StatsTimelineCollector::new()
            .get_legacy_replay_stats_timeline(&replay)
            .map_err(|e| anyhow::anyhow!("timeline error: {e:?}"))?;

        let mut names: HashMap<PlayerId, String> = HashMap::new();
        for p in timeline.replay_meta.player_order() {
            names.insert(p.remote_id.clone(), p.name.clone());
        }

        let mut collector = SnapshotCollector::new();
        let mut processor =
            ReplayProcessor::new(&replay).map_err(|e| anyhow::anyhow!("processor error: {e:?}"))?;
        processor
            .process(&mut collector)
            .map_err(|e| anyhow::anyhow!("process error: {e:?}"))?;
        let snapshots = &collector.snapshots;

        let bumps: Vec<&BumpEvent> = timeline
            .events
            .events
            .iter()
            .filter_map(|e| match &e.payload {
                EventPayload::Bump(b) => Some(b),
                _ => None,
            })
            .collect();

        let demos: Vec<_> = timeline
            .events
            .events
            .iter()
            .filter_map(|e| match &e.payload {
                EventPayload::Demolition(d) => Some(d),
                _ => None,
            })
            .collect();

        let fifty_fifties: Vec<_> = timeline
            .events
            .events
            .iter()
            .filter_map(|e| match &e.payload {
                EventPayload::FiftyFifty(f) => Some(f),
                _ => None,
            })
            .collect();

        let mut frame_to_idx: HashMap<usize, usize> = HashMap::new();
        for (idx, s) in snapshots.iter().enumerate() {
            frame_to_idx.insert(s.frame, idx);
        }

        println!(
            "\n=== {} (frames={}, bumps={}, demos={}) ===",
            path.display(),
            snapshots.len(),
            bumps.len(),
            demos.len()
        );

        let mut near_demo_bumps = 0usize;
        let mut dodge_victim_bumps = 0usize;
        let mut ball_near_bumps = 0usize;
        let mut wall_near_bumps = 0usize;
        let mut high_gap_bumps = 0usize;

        for (i, b) in bumps.iter().enumerate() {
            let init_name = names
                .get(&b.initiator)
                .cloned()
                .unwrap_or_else(|| format!("{:?}", b.initiator));
            let vic_name = names
                .get(&b.victim)
                .cloned()
                .unwrap_or_else(|| format!("{:?}", b.victim));

            let near_demo = demos.iter().any(|d| {
                pair_matches(&d.attacker, &d.victim, &b.initiator, &b.victim)
                    && (d.time - b.time).abs() <= 0.6
            });
            if near_demo {
                near_demo_bumps += 1;
            }
            if b.contact_distance > 15.0 {
                high_gap_bumps += 1;
            }

            let idx = frame_to_idx.get(&b.frame).copied();
            let mut flags = Vec::new();
            if near_demo {
                flags.push("NEAR_DEMO");
            }
            if b.is_team_bump {
                flags.push("TEAM");
            }
            if let Some(idx) = idx {
                let s = &snapshots[idx];
                if let Some(vic) = find_player(s, &b.victim) {
                    let prev_dodge = idx
                        .checked_sub(1)
                        .and_then(|pi| find_player(&snapshots[pi], &b.victim))
                        .is_some_and(|p| p.dodge_active);
                    let next_dodge = snapshots
                        .get(idx + 1)
                        .and_then(|ns| find_player(ns, &b.victim))
                        .is_some_and(|p| p.dodge_active);
                    if vic.dodge_active || prev_dodge || next_dodge {
                        dodge_victim_bumps += 1;
                        flags.push("VIC_DODGE");
                    }
                    if dist_to_wall(pos(vic)) < 180.0 {
                        wall_near_bumps += 1;
                        flags.push("WALL_NEAR");
                    }
                    if let Some(bp) = s.ball_pos
                        && (bp - pos(vic)).length() < 260.0
                    {
                        ball_near_bumps += 1;
                        flags.push("BALL_NEAR");
                    }
                }
            }

            println!(
                "  BUMP #{:2}: f={:5}(res={:5}) t={:6.2} {} -> {} | str={:6.1} conf={:.2} gap={:4.1} close={:5.0} imp={:5.0} flags={:?}",
                i + 1,
                b.frame,
                b.resolved_frame,
                b.time,
                init_name,
                vic_name,
                b.strength,
                b.confidence,
                b.contact_distance,
                b.closing_speed,
                b.victim_impulse,
                flags
            );
            if args.verbose
                && let Some(idx) = idx
            {
                dump_window(snapshots, idx, &b.initiator, &b.victim, &names);
            }
        }
        println!(
            "  Summary: total={}, near_demo={}, vic_dodge={}, ball_near={}, wall_near={}, gap>15={}",
            bumps.len(),
            near_demo_bumps,
            dodge_victim_bumps,
            ball_near_bumps,
            wall_near_bumps,
            high_gap_bumps
        );

        if args.show_missed {
            // Find close car-car encounters where hitbox gap <= 15 uu and there is a big velocity
            // change within [idx, idx+3] not covered by any bump or demo within 0.5s.
            let mut last_reported: HashMap<(PlayerId, PlayerId), f32> = HashMap::new();
            let mut missed_count = 0usize;
            for idx in 1..snapshots.len().saturating_sub(3) {
                let s = &snapshots[idx];
                if !s.is_live_play {
                    continue;
                }
                for i in 0..s.players.len() {
                    for j in (i + 1)..s.players.len() {
                        let pa = &s.players[i];
                        let pb = &s.players[j];
                        let (Some(ra), Some(rb)) = (&pa.rigid_body, &pb.rigid_body) else {
                            continue;
                        };
                        if (pos(pa) - pos(pb)).length() > 300.0 {
                            continue;
                        }
                        let gap = car_hitbox_pair_contact_gap(ra, pa.hitbox, rb, pb.hitbox)
                            .unwrap_or(9999.0);
                        if gap > 20.0 {
                            continue;
                        }
                        // Measure max gravity-compensated dv over 1..=2 live-play frames
                        // requiring observed rigid-body velocities on both endpoints.
                        let Some(prev_snap) = snapshots.get(idx - 1).filter(|p| p.is_live_play)
                        else {
                            continue;
                        };
                        let Some(prev_a) = find_player(prev_snap, &pa.player_id) else {
                            continue;
                        };
                        let Some(prev_b) = find_player(prev_snap, &pb.player_id) else {
                            continue;
                        };
                        let (Some(prev_va), Some(prev_vb)) = (prev_a.velocity(), prev_b.velocity())
                        else {
                            continue;
                        };
                        let mut max_dva = 0.0f32;
                        let mut max_dvb = 0.0f32;
                        let mut max_dva_z = 0.0f32;
                        let mut max_dvb_z = 0.0f32;
                        let mut total_dt = 0.0f32;
                        for k in 0..=2 {
                            let sk = &snapshots[idx + k];
                            if !sk.is_live_play {
                                break;
                            }
                            total_dt += sk.dt;
                            if total_dt > 0.16 {
                                break;
                            }
                            if let Some(ak) = find_player(sk, &pa.player_id)
                                && let Some(va) = ak.velocity()
                            {
                                let dv = va - prev_va - Vec3::new(0.0, 0.0, GRAVITY_Z * total_dt);
                                max_dva = max_dva.max(dv.length());
                                max_dva_z = max_dva_z.max(dv.z);
                            }
                            if let Some(bk) = find_player(sk, &pb.player_id)
                                && let Some(vb) = bk.velocity()
                            {
                                let dv = vb - prev_vb - Vec3::new(0.0, 0.0, GRAVITY_Z * total_dt);
                                max_dvb = max_dvb.max(dv.length());
                                max_dvb_z = max_dvb_z.max(dv.z);
                            }
                        }
                        if max_dva.max(max_dvb) < 350.0 {
                            continue;
                        }
                        let covered_bump = bumps.iter().any(|b| {
                            pair_matches(&b.initiator, &b.victim, &pa.player_id, &pb.player_id)
                                && (b.time - s.time).abs() <= 0.5
                        });
                        let covered_demo = demos.iter().any(|d| {
                            pair_matches(&d.attacker, &d.victim, &pa.player_id, &pb.player_id)
                                && (d.time - s.time).abs() <= 0.6
                        });
                        if covered_bump || covered_demo {
                            continue;
                        }
                        let key = if format!("{:?}", pa.player_id) < format!("{:?}", pb.player_id) {
                            (pa.player_id.clone(), pb.player_id.clone())
                        } else {
                            (pb.player_id.clone(), pa.player_id.clone())
                        };
                        if last_reported.get(&key).is_some_and(|&t| s.time - t < 0.75) {
                            continue;
                        }
                        last_reported.insert(key, s.time);
                        missed_count += 1;
                        let na = names
                            .get(&pa.player_id)
                            .cloned()
                            .unwrap_or_else(|| format!("{:?}", pa.player_id));
                        let nb = names
                            .get(&pb.player_id)
                            .cloned()
                            .unwrap_or_else(|| format!("{:?}", pb.player_id));
                        let near_5050 = fifty_fifties.iter().any(|ff| {
                            if let (Some(p0), Some(p1)) =
                                (&ff.team_zero_player, &ff.team_one_player)
                            {
                                pair_matches(p0, p1, &pa.player_id, &pb.player_id)
                                    && s.time >= ff.start_time - 0.1
                                    && s.time <= ff.resolve_time + 0.4
                            } else {
                                false
                            }
                        });
                        println!(
                            "  CANDIDATE_MISSED #{:2}: f={:5} t={:6.2} {} <-> {} | gap={:4.1} max_dv=({:5.0},{:5.0}) max_dvz=({:4.0},{:4.0}) 5050={}",
                            missed_count,
                            s.frame,
                            s.time,
                            na,
                            nb,
                            gap,
                            max_dva,
                            max_dvb,
                            max_dva_z,
                            max_dvb_z,
                            u8::from(near_5050)
                        );
                        if args.verbose {
                            dump_window(snapshots, idx, &pa.player_id, &pb.player_id, &names);
                        }
                    }
                }
            }
            println!("  Total unflagged close-contact high-dv candidates: {missed_count}");
        }
    }
    Ok(())
}
