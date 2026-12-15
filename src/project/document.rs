use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use super::model::{PlayMode, ProjectSetup};
use super::playlist::Playlist;
use super::{ChannelState, EffectState, Pattern, Project};
use crate::dsp::{EnvelopeParams, Waveform};
use crate::engine::{EngineCommand, MixerTarget};
use crate::instruments::{DrumParams, InstrumentKind};
use crate::sound::wav::{self, WavError, WavFormat};

pub const PROJECT_EXTENSION: &str = "resona";
pub const SAMPLES_FOLDER: &str = "samples";
const FORMAT_VERSION: u32 = 1;

#[derive(Debug, Error)]
pub enum ProjectError {
	#[error("cannot access the project: {0}")]
	Io(#[from] io::Error),

	#[error("the project file is damaged: {0}")]
	Format(#[from] serde_json::Error),

	#[error("cannot read or write a sample: {0}")]
	Sample(#[from] WavError),

	#[error("the project was saved by a newer version of Resona (format {0})")]
	TooNew(u32),
}

#[derive(Debug, Serialize, Deserialize)]
struct ProjectFile {
	version: u32,
	tempo_bpm: f32,
	master_gain_db: f32,
	steps_per_beat: u32,
	beats_per_bar: u32,
	#[serde(default)]
	mode: PlayMode,
	#[serde(default)]
	current_pattern: usize,
	channels: Vec<ChannelFile>,
	patterns: Vec<Pattern>,
	playlist: Playlist,
	#[serde(default)]
	master_inserts: Vec<EffectState>,
}

#[derive(Debug, Serialize, Deserialize)]
struct ChannelFile {
	slot: usize,
	name: String,
	kind: InstrumentKind,
	gain_db: f32,
	pan: f32,
	muted: bool,
	solo: bool,
	waveform: Waveform,
	envelope: EnvelopeParams,
	drum: DrumParams,
	root_note: u8,
	#[serde(default)]
	sample: Option<PathBuf>,
	#[serde(default)]
	inserts: Vec<EffectState>,
}

pub fn project_samples_dir(path: &Path) -> Option<PathBuf> {
	path.parent()
		.map(|folder| folder.join(relative_samples_dir(path)))
}

fn relative_samples_dir(path: &Path) -> PathBuf {
	let owner = sanitize(
		&path
			.file_stem()
			.map(|stem| stem.to_string_lossy().into_owned())
			.unwrap_or_default(),
	);

	Path::new(SAMPLES_FOLDER).join(owner)
}

pub fn project_file_in(folder: &Path, name: &str) -> PathBuf {
	folder.join(format!("{name}.{PROJECT_EXTENSION}"))
}

impl Project {
	pub fn save(&mut self, path: &Path) -> Result<(), ProjectError> {
		self.write_to(path)?;
		self.mark_saved(path.to_path_buf());

		Ok(())
	}

	pub fn save_copy(&self, path: &Path) -> Result<(), ProjectError> {
		self.write_to(path)
	}

	fn write_to(&self, path: &Path) -> Result<(), ProjectError> {
		let folder = path.parent().unwrap_or(Path::new("."));
		let relative_samples = relative_samples_dir(path);
		let samples = folder.join(&relative_samples);

		fs::create_dir_all(folder)?;

		let mut channels = Vec::with_capacity(self.channels.len());

		for channel in &self.channels {
			let sample = match &channel.sample {
				Some(clip) => {
					fs::create_dir_all(&samples)?;

					let file_name = format!("{}-{}.wav", sanitize(&channel.name), channel.slot);
					wav::write(&samples.join(&file_name), clip, WavFormat::Float32)?;

					Some(relative_samples.join(file_name))
				}
				None => None,
			};

			channels.push(ChannelFile {
				slot: channel.slot,
				name: channel.name.clone(),
				kind: channel.kind,
				gain_db: channel.gain_db,
				pan: channel.pan,
				muted: channel.muted,
				solo: channel.solo,
				waveform: channel.waveform,
				envelope: channel.envelope,
				drum: channel.drum,
				root_note: channel.root_note,
				sample,
				inserts: channel.inserts.clone(),
			});
		}

		let file = ProjectFile {
			version: FORMAT_VERSION,
			tempo_bpm: self.tempo_bpm,
			master_gain_db: self.master_gain_db,
			steps_per_beat: self.steps_per_beat,
			beats_per_bar: self.beats_per_bar,
			mode: self.mode,
			current_pattern: self.current_pattern,
			channels,
			patterns: self.patterns.clone(),
			playlist: self.playlist.clone(),
			master_inserts: self.master_inserts.clone(),
		};

		let temporary = path.with_extension(format!("{PROJECT_EXTENSION}.tmp"));
		fs::write(&temporary, serde_json::to_string_pretty(&file)?)?;
		fs::rename(&temporary, path)?;

		Ok(())
	}

	pub fn load(
		path: &Path,
		mut setup: ProjectSetup,
		commands: &mut Vec<EngineCommand>,
	) -> Result<Self, ProjectError> {
		let file: ProjectFile = serde_json::from_str(&fs::read_to_string(path)?)?;

		if file.version > FORMAT_VERSION {
			return Err(ProjectError::TooNew(file.version));
		}

		let folder = path.parent().unwrap_or(Path::new("."));
		let highest_slot = file
			.channels
			.iter()
			.map(|channel| channel.slot + 1)
			.max()
			.unwrap_or(0);

		setup.tempo_bpm = file.tempo_bpm;
		setup.master_gain_db = file.master_gain_db;
		setup.steps_per_beat = file.steps_per_beat;
		setup.beats_per_bar = file.beats_per_bar;
		setup.max_channels = setup.max_channels.max(highest_slot);

		let mut project = Project::new(setup);

		for channel in file.channels {
			let sample = match channel.sample {
				Some(relative) => Some(Arc::new(wav::read(&folder.join(relative))?)),
				None => None,
			};

			project.channels.push(ChannelState {
				slot: channel.slot,
				name: channel.name,
				kind: channel.kind,
				gain_db: channel.gain_db,
				pan: channel.pan,
				muted: channel.muted,
				solo: channel.solo,
				waveform: channel.waveform,
				envelope: channel.envelope.sanitized(),
				drum: channel.drum,
				sample,
				root_note: channel.root_note,
				inserts: channel.inserts,
			});
		}

		if !file.patterns.is_empty() {
			project.patterns = file.patterns;
		}

		project.current_pattern = file.current_pattern.min(project.patterns.len() - 1);
		project.playlist = file.playlist;
		project.mode = file.mode;
		project.master_inserts = file.master_inserts;
		project.selected = (!project.channels.is_empty()).then_some(0);
		project.mixer_target = MixerTarget::Master;
		project.mark_saved(path.to_path_buf());
		project.restore(true);

		for slot in 0..project.max_channels {
			commands.push(EngineCommand::SetChannel { slot, kind: None });
		}

		project.sync_all(commands);

		Ok(project)
	}
}

fn sanitize(name: &str) -> String {
	let cleaned: String = name
		.chars()
		.map(|character| {
			if character.is_alphanumeric() || character == '-' {
				character
			} else {
				'_'
			}
		})
		.collect();

	if cleaned.is_empty() {
		"sample".to_owned()
	} else {
		cleaned
	}
}
