use super::*;

const SPEED_FLIP_HIGH_CONFIDENCE: f32 = 0.75;

/// Per-player accumulated speed-flip stats with execution-quality averages and
/// distributions.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct SpeedFlipStats {
    pub count: u32,
    pub high_confidence_count: u32,
    pub is_last_speed_flip: bool,
    pub last_speed_flip_time: Option<f32>,
    pub last_speed_flip_frame: Option<usize>,
    pub time_since_last_speed_flip: Option<f32>,
    pub frames_since_last_speed_flip: Option<usize>,
    pub last_quality: Option<f32>,
    pub best_quality: f32,
    pub cumulative_quality: f32,
    #[serde(default)]
    pub clean_count: u32,
    #[serde(default)]
    pub elite_quality_count: u32,
    #[serde(default)]
    pub solid_quality_count: u32,
    #[serde(default)]
    pub rough_quality_count: u32,
    #[serde(default)]
    pub boosted_count: u32,
    #[serde(default)]
    pub boostless_count: u32,
    #[serde(default)]
    pub kickoff_count: u32,
    #[serde(default)]
    pub supersonic_count: u32,
    #[serde(default)]
    pub nose_scrape_count: u32,
    #[serde(default)]
    pub last_cancel_onset_ms: Option<f32>,
    #[serde(default)]
    pub best_cancel_onset_ms: Option<f32>,
    #[serde(default)]
    pub cumulative_cancel_onset_ms: f32,
    #[serde(default)]
    pub cancel_onset_sample_count: u32,
    #[serde(default)]
    pub last_dodge_angle_degrees: Option<f32>,
    #[serde(default)]
    pub cumulative_dodge_angle_degrees: f32,
    #[serde(default)]
    pub dodge_angle_sample_count: u32,
    #[serde(default)]
    pub quality_sample_count: u32,
    #[serde(default)]
    pub cumulative_cancel_timing_score: f32,
    #[serde(default)]
    pub cumulative_cancel_hold_score: f32,
    #[serde(default)]
    pub cumulative_dodge_angle_score: f32,
    #[serde(default)]
    pub cumulative_jump_crispness_score: f32,
    #[serde(default)]
    pub cumulative_recovery_score: f32,
    #[serde(default)]
    pub cumulative_boost_efficiency_score: f32,
    #[serde(default)]
    pub boost_efficiency_sample_count: u32,
    #[serde(default)]
    pub cumulative_pre_turn_angle_degrees: f32,
    #[serde(default)]
    pub cumulative_max_height: f32,
    #[serde(default)]
    pub cumulative_first_jump_delay_seconds: f32,
    #[serde(default)]
    pub first_jump_delay_sample_count: u32,
    #[serde(default)]
    pub last_primary_flaw: Option<SpeedFlipFlaw>,
    #[serde(default, skip_serializing_if = "LabeledCounts::is_empty")]
    pub labeled_event_counts: LabeledCounts,
}

impl SpeedFlipStats {
    pub fn average_quality(&self) -> f32 {
        if self.count == 0 {
            0.0
        } else {
            self.cumulative_quality / self.count as f32
        }
    }

    pub fn average_cancel_onset_ms(&self) -> Option<f32> {
        (self.cancel_onset_sample_count > 0)
            .then(|| self.cumulative_cancel_onset_ms / self.cancel_onset_sample_count as f32)
    }

    pub fn average_dodge_angle_degrees(&self) -> Option<f32> {
        (self.dodge_angle_sample_count > 0)
            .then(|| self.cumulative_dodge_angle_degrees / self.dodge_angle_sample_count as f32)
    }

    pub fn average_cancel_timing_score(&self) -> Option<f32> {
        (self.quality_sample_count > 0)
            .then(|| self.cumulative_cancel_timing_score / self.quality_sample_count as f32)
    }

    pub fn average_cancel_hold_score(&self) -> Option<f32> {
        (self.quality_sample_count > 0)
            .then(|| self.cumulative_cancel_hold_score / self.quality_sample_count as f32)
    }

    pub fn average_dodge_angle_score(&self) -> Option<f32> {
        (self.quality_sample_count > 0)
            .then(|| self.cumulative_dodge_angle_score / self.quality_sample_count as f32)
    }

    pub fn average_jump_crispness_score(&self) -> Option<f32> {
        (self.quality_sample_count > 0)
            .then(|| self.cumulative_jump_crispness_score / self.quality_sample_count as f32)
    }

    pub fn average_recovery_score(&self) -> Option<f32> {
        (self.quality_sample_count > 0)
            .then(|| self.cumulative_recovery_score / self.quality_sample_count as f32)
    }

    pub fn average_boost_efficiency_score(&self) -> Option<f32> {
        (self.boost_efficiency_sample_count > 0).then(|| {
            self.cumulative_boost_efficiency_score / self.boost_efficiency_sample_count as f32
        })
    }

    pub fn average_pre_turn_angle_degrees(&self) -> Option<f32> {
        (self.quality_sample_count > 0)
            .then(|| self.cumulative_pre_turn_angle_degrees / self.quality_sample_count as f32)
    }

    pub fn average_max_height(&self) -> Option<f32> {
        (self.quality_sample_count > 0)
            .then(|| self.cumulative_max_height / self.quality_sample_count as f32)
    }

    pub fn average_first_jump_delay_seconds(&self) -> Option<f32> {
        (self.first_jump_delay_sample_count > 0).then(|| {
            self.cumulative_first_jump_delay_seconds / self.first_jump_delay_sample_count as f32
        })
    }

    pub fn flaw_count(&self, flaw: SpeedFlipFlaw) -> u32 {
        self.event_count_with_labels(&[speed_flip_flaw_label(flaw)])
    }

    fn record_event(&mut self, event: &SpeedFlipEvent) {
        let quality_score = event
            .quality
            .as_ref()
            .map_or(event.confidence, |quality| quality.overall_score);
        let boost_mode = event
            .quality
            .as_ref()
            .map_or(SpeedFlipBoostMode::Boostless, |quality| quality.boost_mode);
        let primary_flaw = event.quality.as_ref().map_or_else(
            || {
                if event.confidence >= SPEED_FLIP_HIGH_CONFIDENCE {
                    SpeedFlipFlaw::Clean
                } else {
                    SpeedFlipFlaw::WeakCancel
                }
            },
            |quality| quality.primary_flaw,
        );
        self.labeled_event_counts.increment([
            confidence_band_label(event.confidence >= SPEED_FLIP_HIGH_CONFIDENCE),
            speed_flip_quality_band_label(quality_score),
            speed_flip_boost_mode_label(boost_mode),
            speed_flip_flaw_label(primary_flaw),
        ]);
        self.sync_legacy_counts();
        self.last_speed_flip_time = Some(event.time);
        self.last_speed_flip_frame = Some(event.frame);
        self.last_quality = Some(quality_score);
        self.best_quality = self.best_quality.max(quality_score);
        self.cumulative_quality += quality_score;
        if quality_score >= SPEED_FLIP_ELITE_QUALITY {
            self.elite_quality_count += 1;
        } else if quality_score >= SPEED_FLIP_SOLID_QUALITY {
            self.solid_quality_count += 1;
        } else {
            self.rough_quality_count += 1;
        }
        if event.time_since_kickoff_start > 0.0 {
            self.kickoff_count += 1;
        }
        if let Some(quality) = event.quality.as_ref() {
            self.quality_sample_count += 1;
            self.cumulative_cancel_timing_score += quality.cancel_timing_score;
            self.cumulative_cancel_hold_score += quality.cancel_hold_score;
            self.cumulative_dodge_angle_score += quality.dodge_angle_score;
            self.cumulative_jump_crispness_score += quality.jump_crispness_score;
            self.cumulative_recovery_score += quality.recovery_score;
            self.cumulative_pre_turn_angle_degrees += quality.pre_turn_angle_degrees;
            self.cumulative_max_height += quality.max_height_during_dodge;
            if let Some(boost_eff) = quality.boost_efficiency_score {
                self.cumulative_boost_efficiency_score += boost_eff;
                self.boost_efficiency_sample_count += 1;
            }
            if let Some(jump_delay) = quality.first_jump_to_dodge_seconds {
                self.cumulative_first_jump_delay_seconds += jump_delay;
                self.first_jump_delay_sample_count += 1;
            }
            if quality.reached_supersonic {
                self.supersonic_count += 1;
            }
            if quality.nose_scrape_detected {
                self.nose_scrape_count += 1;
            }
            if quality.primary_flaw == SpeedFlipFlaw::Clean {
                self.clean_count += 1;
            }
            match quality.boost_mode {
                SpeedFlipBoostMode::Boosted => self.boosted_count += 1,
                SpeedFlipBoostMode::Boostless => self.boostless_count += 1,
            }
            if let Some(onset_ms) = quality.cancel_onset_ms {
                self.last_cancel_onset_ms = Some(onset_ms);
                self.best_cancel_onset_ms = Some(
                    self.best_cancel_onset_ms
                        .map_or(onset_ms, |best| best.min(onset_ms)),
                );
                self.cumulative_cancel_onset_ms += onset_ms;
                self.cancel_onset_sample_count += 1;
            }
            if let Some(angle) = quality.dodge_angle_off_forward_degrees {
                self.last_dodge_angle_degrees = Some(angle);
                self.cumulative_dodge_angle_degrees += angle;
                self.dodge_angle_sample_count += 1;
            }
            self.last_primary_flaw = Some(quality.primary_flaw);
        } else {
            if event.confidence >= SPEED_FLIP_HIGH_CONFIDENCE {
                self.clean_count += 1;
            }
            self.boostless_count += 1;
            if event.max_speed >= RL_SUPERSONIC_SPEED {
                self.supersonic_count += 1;
            }
        }
    }

    pub fn event_count_with_labels(&self, labels: &[StatLabel]) -> u32 {
        self.labeled_event_counts.count_matching(labels)
    }

    pub fn complete_labeled_event_counts(&self) -> LabeledCounts {
        LabeledCounts::complete_from_label_sets(
            &[
                &CONFIDENCE_BAND_LABELS,
                &SPEED_FLIP_QUALITY_BAND_LABELS,
                &SPEED_FLIP_BOOST_MODE_LABELS,
                &SPEED_FLIP_FLAW_LABELS,
            ],
            &self.labeled_event_counts,
        )
    }

    fn sync_legacy_counts(&mut self) {
        self.count = self.labeled_event_counts.total();
        self.high_confidence_count = self.event_count_with_labels(&[confidence_band_label(true)]);
    }
}

/// Accumulates speed-flip stats over the replay.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SpeedFlipStatsAccumulator {
    player_stats: HashMap<PlayerId, SpeedFlipStats>,
    current_last_speed_flip_player: Option<PlayerId>,
}

impl SpeedFlipStatsAccumulator {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn player_stats(&self) -> &HashMap<PlayerId, SpeedFlipStats> {
        &self.player_stats
    }

    pub fn begin_sample(&mut self, frame: &FrameInfo) {
        for stats in self.player_stats.values_mut() {
            stats.is_last_speed_flip = false;
            stats.time_since_last_speed_flip = stats
                .last_speed_flip_time
                .map(|time| (frame.time - time).max(0.0));
            stats.frames_since_last_speed_flip = stats
                .last_speed_flip_frame
                .map(|last_frame| frame.frame_number.saturating_sub(last_frame));
        }

        if let Some(player_id) = self.current_last_speed_flip_player.as_ref()
            && let Some(stats) = self.player_stats.get_mut(player_id)
        {
            stats.is_last_speed_flip = true;
        }
    }

    pub fn apply_event(&mut self, event: &SpeedFlipEvent) {
        for stats in self.player_stats.values_mut() {
            stats.is_last_speed_flip = false;
        }

        let stats = self.player_stats.entry(event.player.clone()).or_default();
        stats.record_event(event);
        stats.is_last_speed_flip = true;
        stats.time_since_last_speed_flip = Some(0.0);
        stats.frames_since_last_speed_flip = Some(0);

        self.current_last_speed_flip_player = Some(event.player.clone());
    }

    pub fn reset_current_last_event_marker(&mut self) {
        self.current_last_speed_flip_player = None;
    }
}
