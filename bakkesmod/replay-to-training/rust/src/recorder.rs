//! Safe pack-recording layer the FFI functions are thin wrappers over.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use subtr_actor_training::{Difficulty, Guid, Round, TrainingFile, TrainingPack, TrainingType};

use crate::abi::{TrBallState, TrCarState};
use crate::archetypes::build_round_archetypes;
use crate::mirror::{CaptureMode, mirror_shot, should_mirror};

/// Default pack name for freshly created packs.
pub const DEFAULT_PACK_NAME: &str = "Replay To Training Pack";
/// Default map for freshly created packs, matching the corpus fixtures.
/// TODO(in-game): confirm which map names custom training accepts.
pub const DEFAULT_MAP_NAME: &str = "Park_P";

/// An in-memory training pack being assembled by the plugin.
///
/// Wraps a [`TrainingFile`] (authoritative, so packs opened from disk keep
/// every property this crate does not model) plus the last error message
/// for ABI error reporting.
pub struct RecorderPack {
    file: TrainingFile,
    last_error: String,
    /// The `.tem` path this pack was opened from, when any. Lets
    /// [`RecorderPack::save_to_target`] re-save over the *same* file (this
    /// pack IS that file) while still refusing to clobber a *different* pack
    /// that already lives at some other target path.
    loaded_from: Option<PathBuf>,
    /// Whether the pack's [`TrainingType`] has been decided — by the first
    /// capture's mode, a manual override, or opening a pack from disk. A
    /// fresh pack stays "unset until first capture": the serialized type is
    /// `Training_None` but the first capture (or an explicit
    /// [`RecorderPack::set_training_type`]) assigns the real one.
    /// `TrainingType::None` itself is a legitimate ASSIGNED value (the
    /// manual override offers it for publishing metadata), which is why
    /// this is a separate flag and not `Option`-typed pack state.
    training_type_assigned: bool,
}

/// How a capture is being taken: the semantic [`CaptureMode`] plus the
/// cvar-backed toggles the plugin passes through the ABI.
#[derive(Debug, Clone, Copy)]
pub struct ShotOptions {
    /// Offensive ([`CaptureMode::Shot`]) or defensive
    /// ([`CaptureMode::Save`]) capture; decides the pack type assigned by
    /// the first capture and the orientation convention mirroring enforces.
    pub mode: CaptureMode,
    /// Auto-mirror the whole scenario 180° about field center when the
    /// captured primary car's team does not match the training convention
    /// for `mode` (cvar `replay_to_training_mirror_by_team`).
    pub mirror_by_team: bool,
    /// Write the primary car's forward speed into the spawn mesh's
    /// `VelocityStartSpeed` (cvar `replay_to_training_capture_momentum`).
    pub capture_momentum: bool,
}

impl Default for ShotOptions {
    /// The plugin's cvar defaults: an offensive capture with mirroring and
    /// momentum capture ON.
    fn default() -> ShotOptions {
        ShotOptions {
            mode: CaptureMode::Shot,
            mirror_by_team: true,
            capture_momentum: true,
        }
    }
}

/// Outcome of a non-erroring [`RecorderPack::add_shot`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AddShotOutcome {
    /// The shot was appended; its mode agreed with (or, on the first
    /// capture into a fresh pack, assigned) the pack's training type.
    Added,
    /// The capture was REFUSED: its mode conflicts with the pack's
    /// already-assigned training type (a save capture into a Striker pack
    /// or a shot capture into a Goalie pack), and the `.tem` format has no
    /// per-round type under which the conflicting round could be
    /// represented honestly. NOTHING was added — the pack is untouched.
    /// The caller should point the user at the matching capture command,
    /// or at new_pack/retarget to capture under the other type. (Mirrors
    /// the [`TargetSaveOutcome::RefusedDifferentPack`] refuse-don't-mangle
    /// pattern.)
    RefusedTypeMismatch,
}

/// Outcome of the pre-save clobber check performed by
/// [`RecorderPack::save_to_target`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetSaveOutcome {
    /// The path did not exist; the save created a new file there.
    Created,
    /// The path already held this same pack (matching on-disk GUID, or this
    /// pack was loaded from it); the save wrote the in-memory pack over it.
    /// Because memory is the single source of truth (target files are opened
    /// INTO memory before capture), this is inherently append/non-destructive
    /// — the on-disk rounds are a subset of what is being written back.
    Appended,
    /// The path held a *different* pack and this pack was not loaded from it;
    /// the save was refused to avoid clobbering unrelated rounds.
    RefusedDifferentPack,
}

/// Extracts a top-level numeric field from a flat single-line archetype
/// JSON string without a JSON dependency (the strings are machine-written
/// `"key":value` pairs with no nesting or whitespace).
fn json_number_field(archetype: &str, key: &str) -> Option<f64> {
    let marker = format!("\"{key}\":");
    let start = archetype.find(&marker)? + marker.len();
    let rest = &archetype[start..];
    let end = rest.find([',', '}']).unwrap_or(rest.len());
    rest[..end].trim().parse().ok()
}

/// Formats a [`Guid`] as 32 uppercase hex characters, the game's `.Tem`
/// filename convention.
fn guid_to_hex(guid: Guid) -> String {
    format!(
        "{:08X}{:08X}{:08X}{:08X}",
        guid.a as u32, guid.b as u32, guid.c as u32, guid.d as u32
    )
}

/// Reads the GUID of the `.tem` pack at `path` without disturbing the
/// in-memory pack, returning it as 32 uppercase hex characters. Used by the
/// clobber guard to tell whether a target path already holds a *different*
/// pack. `Ok(None)` when the path does not exist; `Err` for a present but
/// unreadable/unparseable file.
pub fn file_guid_hex(path: &Path) -> Result<Option<String>, String> {
    match std::fs::read(path) {
        Ok(bytes) => {
            let file = TrainingFile::from_bytes(&bytes)
                .map_err(|error| format!("could not parse {}: {error}", path.display()))?;
            let pack = file
                .pack()
                .map_err(|error| format!("not a training pack: {error}"))?;
            Ok(Some(guid_to_hex(pack.guid)))
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(format!("could not read {}: {error}", path.display())),
    }
}

fn unix_time() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}

static GUID_COUNTER: AtomicU64 = AtomicU64::new(1);
static TEMP_FILE_COUNTER: AtomicU64 = AtomicU64::new(1);

/// Generates a pseudo-random GUID from the clock, process id, and a monotonic
/// atomic counter via splitmix64 (no `rand` dependency; uniqueness across
/// same-tick calls, not unpredictability, is what matters here).
fn generate_guid() -> Guid {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos() as u64)
        .unwrap_or(0);
    let seq = GUID_COUNTER.fetch_add(1, Ordering::Relaxed);
    let mut state =
        nanos ^ (u64::from(std::process::id()) << 32) ^ seq.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    let mut next = move || {
        state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    };
    let first = next();
    let second = next();
    Guid {
        a: (first >> 32) as i32,
        b: first as i32,
        c: (second >> 32) as i32,
        d: second as i32,
    }
}

impl RecorderPack {
    /// Creates a fresh pack with a generated GUID, current timestamps, and
    /// corpus-matching defaults. The training type starts UNSET (serialized
    /// as `Training_None` until assigned): the first capture's mode decides
    /// Striker vs Goalie, unless a manual
    /// [`RecorderPack::set_training_type`] override lands first.
    pub fn new() -> RecorderPack {
        let now = unix_time();
        let pack = TrainingPack {
            guid: generate_guid(),
            name: Some(DEFAULT_PACK_NAME.to_string()),
            training_type: TrainingType::None,
            difficulty: Difficulty::Medium,
            map_name: Some(DEFAULT_MAP_NAME.to_string()),
            created_at: now,
            updated_at: now,
            ..TrainingPack::default()
        };
        let file = TrainingFile::from_pack(&pack)
            .expect("constructing a fresh training file from a typed pack cannot fail");
        RecorderPack {
            file,
            last_error: String::new(),
            loaded_from: None,
            training_type_assigned: false,
        }
    }

    /// Opens an existing `.tem` file so new shots append to it. Remembers the
    /// source path so a later [`RecorderPack::save_to_target`] to the same
    /// path is recognized as this pack (not a foreign one).
    pub fn open(path: &Path) -> Result<RecorderPack, String> {
        let bytes = std::fs::read(path)
            .map_err(|error| format!("could not read {}: {error}", path.display()))?;
        let file = TrainingFile::from_bytes(&bytes)
            .map_err(|error| format!("could not parse {}: {error}", path.display()))?;
        // Fail early if the file has no usable training data object.
        file.pack()
            .map_err(|error| format!("not a training pack: {error}"))?;
        Ok(RecorderPack {
            file,
            last_error: String::new(),
            loaded_from: Some(path.to_path_buf()),
            // A pack from disk carries whatever type it was saved with
            // (including a deliberate Training_None); treat it as assigned
            // so mismatched captures are refused instead of silently
            // retyping it.
            training_type_assigned: true,
        })
    }

    /// The `.tem` path this pack was opened from, if any.
    pub fn loaded_from(&self) -> Option<&Path> {
        self.loaded_from.as_deref()
    }

    /// The typed view of the underlying pack.
    pub fn pack(&self) -> Result<TrainingPack, String> {
        self.file.pack().map_err(|error| error.to_string())
    }

    /// Records `error` as the pack's last error and returns it.
    pub fn record_error(&mut self, error: String) -> &str {
        self.last_error = error;
        &self.last_error
    }

    /// The last error message recorded on this pack (empty when none).
    pub fn last_error(&self) -> &str {
        &self.last_error
    }

    pub fn set_name(&mut self, name: Option<&str>) -> Result<(), String> {
        self.file.set_name(name).map_err(|error| error.to_string())
    }

    pub fn set_code(&mut self, code: Option<&str>) -> Result<(), String> {
        self.file.set_code(code).map_err(|error| error.to_string())
    }

    pub fn set_creator_name(&mut self, creator_name: Option<&str>) -> Result<(), String> {
        self.file
            .set_creator_name(creator_name)
            .map_err(|error| error.to_string())
    }

    pub fn set_map_name(&mut self, map_name: &str) -> Result<(), String> {
        self.file
            .set_map_name(map_name)
            .map_err(|error| error.to_string())
    }

    pub fn set_difficulty(&mut self, difficulty: &Difficulty) -> Result<(), String> {
        self.file
            .set_difficulty(difficulty)
            .map_err(|error| error.to_string())
    }

    /// Explicitly sets (or overrides) the pack training type, marking it
    /// assigned so later mismatched-mode captures are refused instead of
    /// re-assigning it.
    pub fn set_training_type(&mut self, training_type: &TrainingType) -> Result<(), String> {
        self.file
            .set_training_type(training_type)
            .map_err(|error| error.to_string())?;
        self.training_type_assigned = true;
        Ok(())
    }

    /// The pack's current training type.
    pub fn training_type(&self) -> Result<TrainingType, String> {
        self.pack().map(|pack| pack.training_type)
    }

    /// Whether the training type has been decided yet (first capture,
    /// manual override, or opened-from-disk); see the field docs.
    pub fn training_type_assigned(&self) -> bool {
        self.training_type_assigned
    }

    /// The pack training type a capture `mode` implies.
    fn mode_training_type(mode: CaptureMode) -> TrainingType {
        match mode {
            CaptureMode::Shot => TrainingType::Striker,
            CaptureMode::Save => TrainingType::Goalie,
        }
    }

    /// The capture mode the plugin's mode-selection cvar should sync to
    /// when this pack becomes the active one: the pack's assigned type is
    /// AUTHORITATIVE, so a Striker pack selects [`CaptureMode::Shot`] and a
    /// Goalie pack selects [`CaptureMode::Save`]. `None` — leave the
    /// current selection untouched — for everything else: an unassigned
    /// (fresh) type, where the selection decides and the first capture
    /// stamps it, and Aerial/None/unmodeled types, which accept either
    /// mode.
    pub fn capture_mode_sync(&self) -> Option<CaptureMode> {
        if !self.training_type_assigned {
            return None;
        }
        match self.training_type() {
            Ok(TrainingType::Striker) => Some(CaptureMode::Shot),
            Ok(TrainingType::Goalie) => Some(CaptureMode::Save),
            _ => None,
        }
    }

    /// Appends a captured shot as a new round.
    ///
    /// * When [`ShotOptions::mirror_by_team`] is set and the captured
    ///   primary car's team does not match the training convention for the
    ///   mode (see [`crate::mirror`]), the WHOLE scenario is mirrored 180°
    ///   about field center before serialization.
    /// * The first capture into a type-unset pack assigns the pack type
    ///   from the mode (shot → Striker, save → Goalie). `ETrainingType` is
    ///   pack-level in the `.tem` format — rounds cannot be tagged — so a
    ///   capture whose mode conflicts with the already-assigned type is
    ///   REFUSED: [`AddShotOutcome::RefusedTypeMismatch`] is returned and
    ///   the pack is left completely untouched.
    pub fn add_shot(
        &mut self,
        ball: &TrBallState,
        cars: &[TrCarState],
        time_limit: f32,
        options: &ShotOptions,
    ) -> Result<AddShotOutcome, String> {
        // Refusal check FIRST, before any mutation, so a refused capture
        // leaves the pack byte-identical.
        if self.training_type_assigned {
            let current = self.training_type()?;
            let implied = Self::mode_training_type(options.mode);
            // Only the two mode-implied types can conflict with a mode;
            // Aerial/None/other packs accept either capture command (they
            // are manual-override territory).
            if current != implied && matches!(current, TrainingType::Striker | TrainingType::Goalie)
            {
                return Ok(AddShotOutcome::RefusedTypeMismatch);
            }
        }

        let mut ball = *ball;
        let mut cars = cars.to_vec();
        let primary_team = cars
            .iter()
            .find(|car| car.is_primary != 0)
            .or_else(|| cars.first())
            .map(|car| car.team);
        // Mirroring uses the capture's effective mode, which the refusal
        // gate above guarantees agrees with the pack type.
        if options.mirror_by_team
            && primary_team.is_some_and(|team| should_mirror(options.mode, team))
        {
            mirror_shot(&mut ball, &mut cars);
        }

        if !self.training_type_assigned {
            self.set_training_type(&Self::mode_training_type(options.mode))?;
        }

        let round = Round {
            time_limit,
            serialized_archetypes: build_round_archetypes(&ball, &cars, options.capture_momentum),
        };
        self.file
            .add_round(&round)
            .map_err(|error| error.to_string())?;
        Ok(AddShotOutcome::Added)
    }

    /// Removes the shot (round) at `index`.
    pub fn remove_shot(&mut self, index: usize) -> Result<(), String> {
        self.file
            .remove_round(index)
            .map(|_| ())
            .map_err(|error| error.to_string())
    }

    /// Number of shots (rounds) currently in the pack, including any that
    /// were already present in an opened file.
    pub fn shot_count(&self) -> usize {
        self.file.rounds().map(|rounds| rounds.len()).unwrap_or(0)
    }

    /// A short human-readable summary of the shot at `index` for the
    /// settings-window list, e.g. `ball (24, 4269, 224), 1 car, 10s`.
    pub fn shot_summary(&self, index: usize) -> Option<String> {
        let rounds = self.file.rounds().ok()?;
        let round = rounds.get(index)?;
        let mut ball_location = None;
        let mut car_count = 0usize;
        for archetype in &round.serialized_archetypes {
            if archetype.contains("\"IsPC\"") {
                car_count += 1;
            } else if archetype.contains("Ball_GameEditor")
                && let (Some(x), Some(y), Some(z)) = (
                    json_number_field(archetype, "StartLocationX"),
                    json_number_field(archetype, "StartLocationY"),
                    json_number_field(archetype, "StartLocationZ"),
                )
            {
                ball_location = Some((x, y, z));
            }
        }
        let ball_text = match ball_location {
            Some((x, y, z)) => format!("ball ({x:.0}, {y:.0}, {z:.0})"),
            None => "no ball".to_string(),
        };
        let car_text = if car_count == 1 { "car" } else { "cars" };
        Some(format!(
            "{ball_text}, {car_count} {car_text}, {:.0}s",
            round.time_limit
        ))
    }

    /// The pack GUID as 32 uppercase hex characters, matching the game's
    /// `.Tem` filename convention.
    pub fn guid_hex(&self) -> String {
        let guid = self.file.pack().map(|pack| pack.guid).unwrap_or_default();
        guid_to_hex(guid)
    }

    /// Whether writing the in-memory pack to `path` would clobber a
    /// *different* pack already living there. Returns [`TargetSaveOutcome`]
    /// WITHOUT writing anything (the plugin uses this to decide/warn before a
    /// destructive overwrite):
    ///
    /// * [`TargetSaveOutcome::Created`] — nothing at `path` yet,
    /// * [`TargetSaveOutcome::Appended`] — `path` holds THIS pack (matching
    ///   GUID, or this pack was loaded from `path`), so writing memory back
    ///   is non-destructive,
    /// * [`TargetSaveOutcome::RefusedDifferentPack`] — `path` holds a
    ///   different pack this session did not load, so overwriting would drop
    ///   its rounds.
    pub fn classify_target_save(&self, path: &Path) -> Result<TargetSaveOutcome, String> {
        if self.loaded_from.as_deref() == Some(path) {
            return Ok(TargetSaveOutcome::Appended);
        }
        match file_guid_hex(path)? {
            None => Ok(TargetSaveOutcome::Created),
            Some(disk_guid) if disk_guid == self.guid_hex() => Ok(TargetSaveOutcome::Appended),
            Some(_) => Ok(TargetSaveOutcome::RefusedDifferentPack),
        }
    }

    /// Saves the in-memory pack to a target `path`, enforcing the
    /// non-destructive guard: if `path` already holds a DIFFERENT pack (see
    /// [`RecorderPack::classify_target_save`]) the write is refused and
    /// [`TargetSaveOutcome::RefusedDifferentPack`] is returned with nothing
    /// written.
    ///
    /// This is inherently append-only: the plugin seeds memory from the
    /// target file (via [`RecorderPack::open`]) before capturing, so the
    /// in-memory pack is a superset of the on-disk rounds. Memory is the
    /// single source of truth — this never re-reads and merges at the I/O
    /// layer (which would double-count rounds).
    ///
    /// On a successful write the path becomes this pack's `loaded_from`, so
    /// subsequent saves to it are recognized as the same pack.
    pub fn save_to_target(&mut self, path: &Path) -> Result<TargetSaveOutcome, String> {
        let outcome = self.classify_target_save(path)?;
        if outcome == TargetSaveOutcome::RefusedDifferentPack {
            return Ok(outcome);
        }
        self.save(path)?;
        self.loaded_from = Some(path.to_path_buf());
        Ok(outcome)
    }

    /// Serializes, encrypts, and writes the pack to `path`, creating parent
    /// directories and refreshing `UpdatedAt`.
    pub fn save(&mut self, path: &Path) -> Result<(), String> {
        self.file
            .set_updated_at(unix_time())
            .map_err(|error| error.to_string())?;
        let bytes = self
            .file
            .to_bytes()
            .map_err(|error| format!("could not serialize pack: {error}"))?;
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent)
                .map_err(|error| format!("could not create {}: {error}", parent.display()))?;
        }
        let file_name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("pack");
        let seq = TEMP_FILE_COUNTER.fetch_add(1, Ordering::Relaxed);
        let temp_name = format!(".{file_name}.{}.{seq}.tmp", std::process::id());
        let temp_path = match path.parent() {
            Some(parent) if !parent.as_os_str().is_empty() => parent.join(temp_name),
            _ => PathBuf::from(temp_name),
        };
        if let Err(error) = std::fs::write(&temp_path, &bytes) {
            let _ = std::fs::remove_file(&temp_path);
            return Err(format!("could not write {}: {error}", temp_path.display()));
        }
        if let Err(error) = std::fs::rename(&temp_path, path) {
            let _ = std::fs::remove_file(&temp_path);
            return Err(format!("could not write {}: {error}", path.display()));
        }
        Ok(())
    }
}

impl Default for RecorderPack {
    fn default() -> Self {
        RecorderPack::new()
    }
}

#[cfg(test)]
#[path = "recorder_tests.rs"]
mod tests;
