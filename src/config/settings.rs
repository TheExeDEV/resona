use std::fs;
use std::io;
use std::ops::RangeInclusive;
use std::path::{Path, PathBuf};

use directories::UserDirs;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use super::paths::{default_projects_dir, workspace_dir};
use super::{AppearanceSettings, Rgb};
use crate::dsp::{EnvelopeParams, Waveform};
use crate::engine::TEMPO_RANGE;
use crate::instruments::{DrumParams, InstrumentKind};
use crate::sound::wav::WavFormat;

pub const GAIN_DB_RANGE: RangeInclusive<f32> = -60.0..=6.0;

const UNIT_RANGE: RangeInclusive<f32> = 0.0..=1.0;
const TUNING_RANGE: RangeInclusive<f32> = 400.0..=480.0;
const GAIN_RAMP_MS_RANGE: RangeInclusive<f32> = 0.0..=1000.0;
const VOICE_RANGE: RangeInclusive<usize> = 1..=128;
const BLOCK_FRAMES_RANGE: RangeInclusive<usize> = 16..=8192;
const QUEUE_CAPACITY_RANGE: RangeInclusive<usize> = 16..=65_536;
const BEATS_PER_BAR_RANGE: RangeInclusive<u32> = 1..=32;
const REFRESH_RATE_RANGE: RangeInclusive<u32> = 10..=240;
const OCTAVE_RANGE: RangeInclusive<u8> = 0..=8;
const CHANNEL_RANGE: RangeInclusive<usize> = 1..=256;
const STEPS_PER_BEAT_RANGE: RangeInclusive<u32> = 1..=16;
const PATTERN_STEPS_RANGE: RangeInclusive<u32> = 1..=256;
const UNDO_RANGE: RangeInclusive<usize> = 0..=1000;
const BUFFER_SECONDS_RANGE: RangeInclusive<f32> = 0.5..=30.0;
const EXPORT_LOOPS_RANGE: RangeInclusive<u32> = 1..=1000;
const TRACK_RANGE: RangeInclusive<usize> = 1..=500;
const FFT_SIZE_RANGE: RangeInclusive<usize> = 256..=16_384;

pub const THEME_REVISION: u32 = 3;

#[derive(Debug, Error)]
pub enum ConfigError {
	#[error("cannot access settings file: {0}")]
	Io(#[from] io::Error),

	#[error("settings file is invalid: {0}")]
	Parse(#[from] toml::de::Error),

	#[error("cannot serialize settings: {0}")]
	Serialize(#[from] toml::ser::Error),
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
	pub audio: AudioSettings,
	pub engine: EngineSettings,
	pub synth: SynthSettings,
	pub metronome: MetronomeSettings,
	pub sequencer: SequencerSettings,
	pub drums: DrumKitSettings,
	pub sampler: SamplerSettings,
	pub recording: RecordingSettings,
	pub editor: EditorSettings,
	pub export: ExportSettings,
	pub browser: BrowserSettings,
	pub project: ProjectSettings,
	pub ui: UiSettings,
	pub theme: ThemeSettings,
	pub appearance: AppearanceSettings,
	pub keyboard: KeyboardSettings,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SequencerSettings {
	pub steps_per_beat: u32,
	pub pattern_steps: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DrumKitSettings {
	pub kick: DrumParams,
	pub snare: DrumParams,
	pub hi_hat: DrumParams,
	pub clap: DrumParams,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SamplerSettings {
	pub voices: usize,
	pub release_ms: f32,
	pub root_note: u8,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RecordingSettings {
	pub input_device: Option<String>,
	pub buffer_seconds: f32,
	pub play_while_recording: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct EditorSettings {
	pub undo_levels: usize,
	pub normalize_target_db: f32,
	pub gain_step_db: f32,
	pub summary_block_frames: usize,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ExportSettings {
	pub loops: u32,
	pub tail_seconds: f32,
	pub format: WavFormat,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BrowserSettings {
	pub sample_folders: Vec<PathBuf>,
	pub plugin_folders: Vec<PathBuf>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ProjectSettings {
	pub default_channels: Vec<InstrumentKind>,
	pub playlist_tracks: usize,
	pub projects_folder: PathBuf,
	pub recent: Vec<PathBuf>,
	pub max_recent: usize,
	pub show_start_screen: bool,
	pub autosave_seconds: u32,
}

impl ProjectSettings {
	pub fn remember(&mut self, path: &Path) {
		self.recent.retain(|recent| recent != path);
		self.recent.insert(0, path.to_path_buf());
		self.recent.truncate(self.max_recent.max(1));
	}

	pub fn forget(&mut self, path: &Path) {
		self.recent.retain(|recent| recent != path);
	}
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AudioSettings {
	pub output_device: Option<String>,
	pub sample_rate: Option<u32>,
	pub buffer_frames: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct EngineSettings {
	pub tempo_bpm: f32,
	pub beats_per_bar: u32,
	pub master_gain_db: f32,
	pub gain_ramp_ms: f32,
	pub max_block_frames: usize,
	pub command_queue_capacity: usize,
	pub max_channels: usize,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SynthSettings {
	pub max_voices: usize,
	pub waveform: Waveform,
	pub envelope: EnvelopeParams,
	pub tuning_hz: f32,
	pub voice_gain_db: f32,
	pub default_velocity: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MetronomeSettings {
	pub enabled: bool,
	pub click_frequency_hz: f32,
	pub accent_frequency_hz: f32,
	pub click_duration_ms: f32,
	pub gain_db: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UiSettings {
	pub start_maximized: bool,
	pub window_width: f32,
	pub window_height: f32,
	pub refresh_rate_hz: u32,
	pub meter_floor_db: f32,
	pub meter_falloff_db_per_second: f32,
	pub keyboard_octave: u8,
	pub show_browser: bool,
	pub show_inspector: bool,
	pub show_mixer: bool,
	pub playlist_step_width: f32,
	pub playlist_track_height: f32,
	pub spectrum_fft_size: usize,
	pub spectrum_floor_db: f32,
	pub spectrum_falloff_db_per_second: f32,
	pub browser_width: f32,
	pub inspector_width: f32,
	pub mixer_height: f32,
	pub piano_roll_lowest_note: u8,
	pub piano_roll_highest_note: u8,
	pub piano_roll_row_height: f32,
	pub step_width: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ThemeSettings {
	#[serde(default)]
	pub revision: u32,
	pub accent: Rgb,
	pub meter_low: Rgb,
	pub meter_mid: Rgb,
	pub meter_high: Rgb,
	pub meter_mid_threshold_db: f32,
	pub meter_high_threshold_db: f32,
	pub white_key: Rgb,
	pub black_key: Rgb,
	pub step_off: Rgb,
	pub step_off_alternate: Rgb,
	pub note: Rgb,
	pub waveform: Rgb,
	pub selection: Rgb,
	pub playhead: Rgb,
	pub song_playhead: Rgb,
	pub palette: Vec<Rgb>,
	pub background: Rgb,
	pub panel: Rgb,
	pub window: Rgb,
	pub stripe: Rgb,
	pub widget: Rgb,
	pub widget_hovered: Rgb,
	pub corner_radius: u8,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct KeyboardSettings {
	pub play_stop: String,
	pub octave_down: String,
	pub octave_up: String,
	pub note_keys: Vec<String>,
}

impl Settings {
	pub fn load(path: &Path) -> Result<Self, ConfigError> {
		let text = fs::read_to_string(path)?;

		Ok(toml::from_str::<Self>(&text)?.sanitized())
	}

	pub fn load_or_create(path: &Path) -> Self {
		match Self::load(path) {
			Ok(settings) => settings,
			Err(ConfigError::Io(error)) if error.kind() == io::ErrorKind::NotFound => {
				let settings = Self::default();

				if let Err(error) = settings.save(path) {
					log::warn!("could not write default settings to {}: {error}", path.display());
				}

				settings
			}
			Err(error) => {
				log::warn!("{} - using defaults: {error}", path.display());

				Self::default()
			}
		}
	}

	pub fn save(&self, path: &Path) -> Result<(), ConfigError> {
		if let Some(parent) = path.parent() {
			fs::create_dir_all(parent)?;
		}

		fs::write(path, toml::to_string_pretty(self)?)?;

		Ok(())
	}

	pub fn sanitized(mut self) -> Self {
		let defaults = Self::default();

		let engine = &mut self.engine;
		engine.tempo_bpm = clamp_finite(engine.tempo_bpm, &TEMPO_RANGE, defaults.engine.tempo_bpm);
		engine.gain_ramp_ms = clamp_finite(
			engine.gain_ramp_ms,
			&GAIN_RAMP_MS_RANGE,
			defaults.engine.gain_ramp_ms,
		);
		engine.master_gain_db = clamp_finite(
			engine.master_gain_db,
			&GAIN_DB_RANGE,
			defaults.engine.master_gain_db,
		);
		engine.beats_per_bar = clamp_range(engine.beats_per_bar, &BEATS_PER_BAR_RANGE);
		engine.max_block_frames = clamp_range(engine.max_block_frames, &BLOCK_FRAMES_RANGE);
		engine.command_queue_capacity = clamp_range(engine.command_queue_capacity, &QUEUE_CAPACITY_RANGE);
		engine.max_channels = clamp_range(engine.max_channels, &CHANNEL_RANGE);

		let synth = &mut self.synth;
		synth.max_voices = clamp_range(synth.max_voices, &VOICE_RANGE);
		synth.tuning_hz = clamp_finite(synth.tuning_hz, &TUNING_RANGE, defaults.synth.tuning_hz);
		synth.voice_gain_db = clamp_finite(synth.voice_gain_db, &GAIN_DB_RANGE, defaults.synth.voice_gain_db);
		synth.default_velocity = clamp_finite(
			synth.default_velocity,
			&UNIT_RANGE,
			defaults.synth.default_velocity,
		);
		synth.envelope = synth.envelope.sanitized();

		let metronome = &mut self.metronome;
		metronome.gain_db = clamp_finite(metronome.gain_db, &GAIN_DB_RANGE, defaults.metronome.gain_db);

		let sequencer = &mut self.sequencer;
		sequencer.steps_per_beat = clamp_range(sequencer.steps_per_beat, &STEPS_PER_BEAT_RANGE);
		sequencer.pattern_steps = clamp_range(sequencer.pattern_steps, &PATTERN_STEPS_RANGE);

		self.sampler.voices = clamp_range(self.sampler.voices, &VOICE_RANGE);
		self.project.playlist_tracks = clamp_range(self.project.playlist_tracks, &TRACK_RANGE);
		self.editor.undo_levels = clamp_range(self.editor.undo_levels, &UNDO_RANGE);
		self.editor.summary_block_frames = self.editor.summary_block_frames.max(16);
		self.export.loops = clamp_range(self.export.loops, &EXPORT_LOOPS_RANGE);
		self.recording.buffer_seconds = clamp_finite(
			self.recording.buffer_seconds,
			&BUFFER_SECONDS_RANGE,
			defaults.recording.buffer_seconds,
		);

		let ui = &mut self.ui;
		ui.refresh_rate_hz = clamp_range(ui.refresh_rate_hz, &REFRESH_RATE_RANGE);
		ui.keyboard_octave = clamp_range(ui.keyboard_octave, &OCTAVE_RANGE);
		ui.spectrum_fft_size = clamp_range(ui.spectrum_fft_size.next_power_of_two(), &FFT_SIZE_RANGE);

		if ui.piano_roll_lowest_note >= ui.piano_roll_highest_note {
			ui.piano_roll_lowest_note = defaults.ui.piano_roll_lowest_note;
			ui.piano_roll_highest_note = defaults.ui.piano_roll_highest_note;
		}

		if self.project.projects_folder == workspace_dir() {
			self.project.projects_folder = default_projects_dir();
		}

		if self.theme.revision < THEME_REVISION {
			self.theme = defaults.theme;
		}

		self.appearance = self.appearance.sanitized();

		self
	}
}

impl Default for AudioSettings {
	fn default() -> Self {
		Self {
			output_device: None,
			sample_rate: None,
			buffer_frames: Some(256),
		}
	}
}

impl Default for EngineSettings {
	fn default() -> Self {
		Self {
			tempo_bpm: 130.0,
			beats_per_bar: 4,
			master_gain_db: 0.0,
			gain_ramp_ms: 20.0,
			max_block_frames: 256,
			command_queue_capacity: 4096,
			max_channels: 64,
		}
	}
}

impl Default for SynthSettings {
	fn default() -> Self {
		Self {
			max_voices: 16,
			waveform: Waveform::Saw,
			envelope: EnvelopeParams::default(),
			tuning_hz: 440.0,
			voice_gain_db: -12.0,
			default_velocity: 0.8,
		}
	}
}

impl Default for MetronomeSettings {
	fn default() -> Self {
		Self {
			enabled: false,
			click_frequency_hz: 880.0,
			accent_frequency_hz: 1760.0,
			click_duration_ms: 40.0,
			gain_db: -6.0,
		}
	}
}

impl Default for UiSettings {
	fn default() -> Self {
		Self {
			start_maximized: true,
			window_width: 1280.0,
			window_height: 800.0,
			refresh_rate_hz: 60,
			meter_floor_db: -60.0,
			meter_falloff_db_per_second: 24.0,
			keyboard_octave: 4,
			show_browser: true,
			show_inspector: true,
			show_mixer: true,
			playlist_step_width: 6.0,
			playlist_track_height: 46.0,
			spectrum_fft_size: 2048,
			spectrum_floor_db: -90.0,
			spectrum_falloff_db_per_second: 60.0,
			browser_width: 220.0,
			inspector_width: 300.0,
			mixer_height: 250.0,
			piano_roll_lowest_note: 36,
			piano_roll_highest_note: 84,
			piano_roll_row_height: 14.0,
			step_width: 28.0,
		}
	}
}

impl Default for SequencerSettings {
	fn default() -> Self {
		Self {
			steps_per_beat: 4,
			pattern_steps: 16,
		}
	}
}

impl Default for DrumKitSettings {
	fn default() -> Self {
		Self {
			kick: DrumParams::kick(),
			snare: DrumParams::snare(),
			hi_hat: DrumParams::hi_hat(),
			clap: DrumParams::clap(),
		}
	}
}

impl DrumKitSettings {
	pub fn for_kind(&self, kind: InstrumentKind) -> DrumParams {
		match kind {
			InstrumentKind::Snare => self.snare,
			InstrumentKind::HiHat => self.hi_hat,
			InstrumentKind::Clap => self.clap,
			_ => self.kick,
		}
	}
}

impl Default for SamplerSettings {
	fn default() -> Self {
		Self {
			voices: 16,
			release_ms: 8.0,
			root_note: 60,
		}
	}
}

impl Default for RecordingSettings {
	fn default() -> Self {
		Self {
			input_device: None,
			buffer_seconds: 4.0,
			play_while_recording: false,
		}
	}
}

impl Default for EditorSettings {
	fn default() -> Self {
		Self {
			undo_levels: 32,
			normalize_target_db: -0.3,
			gain_step_db: 3.0,
			summary_block_frames: 256,
		}
	}
}

impl Default for ExportSettings {
	fn default() -> Self {
		Self {
			loops: 4,
			tail_seconds: 2.0,
			format: WavFormat::Pcm24,
		}
	}
}

impl Default for BrowserSettings {
	fn default() -> Self {
		Self {
			sample_folders: UserDirs::new()
				.and_then(|dirs| dirs.audio_dir().map(Path::to_path_buf))
				.into_iter()
				.collect(),
			plugin_folders: Vec::new(),
		}
	}
}

impl Default for ProjectSettings {
	fn default() -> Self {
		Self {
			default_channels: vec![
				InstrumentKind::Kick,
				InstrumentKind::Clap,
				InstrumentKind::HiHat,
				InstrumentKind::Snare,
				InstrumentKind::Synth,
			],
			playlist_tracks: 16,
			projects_folder: default_projects_dir(),
			recent: Vec::new(),
			max_recent: 12,
			show_start_screen: true,
			autosave_seconds: 30,
		}
	}
}

impl Default for ThemeSettings {
	fn default() -> Self {
		Self {
			revision: THEME_REVISION,
			accent: Rgb::new(0x5C, 0xCB, 0xFF),
			meter_low: Rgb::new(0x46, 0xC8, 0xFF),
			meter_mid: Rgb::new(0xFF, 0xB5, 0x47),
			meter_high: Rgb::new(0xFF, 0x4D, 0x3D),
			meter_mid_threshold_db: -12.0,
			meter_high_threshold_db: -3.0,
			white_key: Rgb::new(0xE4, 0xE7, 0xEE),
			black_key: Rgb::new(0x15, 0x18, 0x20),
			step_off: Rgb::new(0x22, 0x27, 0x33),
			step_off_alternate: Rgb::new(0x2A, 0x30, 0x3E),
			note: Rgb::new(0x5C, 0xCB, 0xFF),
			waveform: Rgb::new(0x8F, 0xD8, 0xFF),
			selection: Rgb::new(0x24, 0x50, 0x6A),
			playhead: Rgb::new(0xF4, 0xF6, 0xFA),
			song_playhead: Rgb::new(0xFF, 0xB5, 0x47),
			background: Rgb::new(0x0B, 0x0E, 0x14),
			panel: Rgb::new(0x16, 0x1A, 0x22),
			window: Rgb::new(0x1A, 0x1F, 0x28),
			stripe: Rgb::new(0x19, 0x1D, 0x26),
			widget: Rgb::new(0x23, 0x28, 0x35),
			widget_hovered: Rgb::new(0x2C, 0x33, 0x42),
			corner_radius: 8,
			palette: vec![
				Rgb::new(0x6E, 0x8F, 0xBF),
				Rgb::new(0x5F, 0xA8, 0xA0),
				Rgb::new(0x9D, 0xB3, 0x6B),
				Rgb::new(0xC9, 0xA5, 0x5B),
				Rgb::new(0xC7, 0x7D, 0x5E),
				Rgb::new(0xB8, 0x6F, 0x86),
				Rgb::new(0x8F, 0x7D, 0xB8),
				Rgb::new(0x6C, 0x9F, 0xC9),
				Rgb::new(0x7F, 0xB5, 0x8F),
				Rgb::new(0xB5, 0xA0, 0x7A),
				Rgb::new(0xA0, 0x84, 0x8F),
				Rgb::new(0x7C, 0x8A, 0xA6),
			],
		}
	}
}

impl Default for KeyboardSettings {
	fn default() -> Self {
		const NOTE_KEYS: [&str; 29] = [
			"Z", "S", "X", "D", "C", "V", "G", "B", "H", "N", "J", "M", "Q", "2", "W", "3", "E", "R", "5",
			"T", "6", "Y", "7", "U", "I", "9", "O", "0", "P",
		];

		Self {
			play_stop: "Space".to_owned(),
			octave_down: "Minus".to_owned(),
			octave_up: "Equals".to_owned(),
			note_keys: NOTE_KEYS.iter().map(|&key| key.to_owned()).collect(),
		}
	}
}

fn clamp_finite(value: f32, range: &RangeInclusive<f32>, fallback: f32) -> f32 {
	if value.is_finite() {
		value.clamp(*range.start(), *range.end())
	} else {
		fallback
	}
}

fn clamp_range<T: PartialOrd + Copy>(value: T, range: &RangeInclusive<T>) -> T {
	if value < *range.start() {
		*range.start()
	} else if value > *range.end() {
		*range.end()
	} else {
		value
	}
}
