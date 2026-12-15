use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use super::playlist::{ClipSource, Playlist, PlaylistClip};
use super::song::{Song, compile, steps_for_seconds};
use super::{ChannelState, EffectState, Pattern};
use crate::config::{DrumKitSettings, Settings};
use crate::dsp::units::db_to_gain;
use crate::dsp::{EnvelopeParams, Waveform};
use crate::effects::EffectKind;
use crate::engine::{EngineCommand, MAX_INSERTS, MixerTarget, Note};
use crate::instruments::{DrumParams, InstrumentKind};
use crate::plugins::PluginReference;
use crate::sound::AudioClip;

const UNTITLED: &str = "Untitled";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PlayMode {
	#[default]
	Pattern,
	Song,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ChannelDefaults {
	pub waveform: Waveform,
	pub envelope: EnvelopeParams,
	pub drums: DrumKitSettings,
	pub root_note: u8,
	pub velocity: f32,
}

impl ChannelDefaults {
	pub fn from_settings(settings: &Settings) -> Self {
		Self {
			waveform: settings.synth.waveform,
			envelope: settings.synth.envelope,
			drums: settings.drums.clone(),
			root_note: settings.sampler.root_note,
			velocity: settings.synth.default_velocity,
		}
	}
}

#[derive(Clone, Debug, PartialEq)]
pub struct ProjectSetup {
	pub defaults: ChannelDefaults,
	pub tempo_bpm: f32,
	pub master_gain_db: f32,
	pub steps_per_beat: u32,
	pub beats_per_bar: u32,
	pub pattern_steps: u32,
	pub track_count: usize,
	pub max_channels: usize,
	pub sample_rate: f32,
}

impl ProjectSetup {
	pub fn from_settings(settings: &Settings, max_channels: usize, sample_rate: f32) -> Self {
		Self {
			defaults: ChannelDefaults::from_settings(settings),
			tempo_bpm: settings.engine.tempo_bpm,
			master_gain_db: settings.engine.master_gain_db,
			steps_per_beat: settings.sequencer.steps_per_beat,
			beats_per_bar: settings.engine.beats_per_bar,
			pattern_steps: settings.sequencer.pattern_steps,
			track_count: settings.project.playlist_tracks,
			max_channels,
			sample_rate,
		}
	}
}

#[derive(Debug)]
pub struct Project {
	pub(super) name: String,
	pub(super) path: Option<PathBuf>,
	pub(super) channels: Vec<ChannelState>,
	pub(super) patterns: Vec<Pattern>,
	pub(super) current_pattern: usize,
	pub(super) playlist: Playlist,
	pub(super) mode: PlayMode,
	pub(super) master_inserts: Vec<EffectState>,
	pub(super) master_gain_db: f32,
	pub(super) tempo_bpm: f32,
	pub(super) steps_per_beat: u32,
	pub(super) beats_per_bar: u32,
	pub(super) default_pattern_steps: u32,
	pub(super) track_count: usize,
	pub(super) max_channels: usize,
	pub(super) sample_rate: f32,
	pub(super) selected: Option<usize>,
	pub(super) mixer_target: MixerTarget,
	pub(super) defaults: ChannelDefaults,
	revision: u64,
	saved_revision: u64,
}

impl Project {
	pub fn new(setup: ProjectSetup) -> Self {
		let pattern_steps = setup.pattern_steps.max(1);

		Self {
			name: UNTITLED.to_owned(),
			path: None,
			channels: Vec::new(),
			patterns: vec![Pattern::new("Pattern 1", pattern_steps, 0)],
			current_pattern: 0,
			playlist: Playlist::new(setup.track_count.max(1)),
			mode: PlayMode::Pattern,
			master_inserts: Vec::new(),
			master_gain_db: setup.master_gain_db,
			tempo_bpm: setup.tempo_bpm,
			steps_per_beat: setup.steps_per_beat.max(1),
			beats_per_bar: setup.beats_per_bar.max(1),
			default_pattern_steps: pattern_steps,
			track_count: setup.track_count.max(1),
			max_channels: setup.max_channels.max(1),
			sample_rate: setup.sample_rate,
			selected: None,
			mixer_target: MixerTarget::Master,
			defaults: setup.defaults,
			revision: 0,
			saved_revision: 0,
		}
	}

	pub fn from_settings(
		settings: &Settings,
		max_channels: usize,
		sample_rate: f32,
		commands: &mut Vec<EngineCommand>,
	) -> Self {
		let mut project = Self::new(ProjectSetup::from_settings(settings, max_channels, sample_rate));

		project.reset(&settings.project.default_channels, commands);

		project
	}

	pub fn reset(&mut self, kinds: &[InstrumentKind], commands: &mut Vec<EngineCommand>) {
		while !self.channels.is_empty() {
			self.remove_channel(0, commands);
		}

		self.patterns = vec![Pattern::new("Pattern 1", self.default_pattern_steps, 0)];
		self.current_pattern = 0;
		self.playlist = Playlist::new(self.track_count);
		self.mode = PlayMode::Pattern;
		self.master_inserts.clear();
		self.name = UNTITLED.to_owned();
		self.path = None;

		for &kind in kinds {
			self.add_channel(kind, commands);
		}

		self.selected = (!self.channels.is_empty()).then_some(0);
		self.mixer_target = MixerTarget::Master;
		self.sync_all(commands);
		self.revision = 0;
		self.saved_revision = 0;
	}

	pub fn name(&self) -> &str {
		&self.name
	}

	pub fn path(&self) -> Option<&Path> {
		self.path.as_deref()
	}

	pub fn is_dirty(&self) -> bool {
		self.revision != self.saved_revision
	}

	pub fn detach_from_file(&mut self) {
		self.path = None;
		self.touch();
	}

	pub fn mark_saved(&mut self, path: PathBuf) {
		self.name = path
			.file_stem()
			.map(|stem| stem.to_string_lossy().into_owned())
			.unwrap_or_else(|| UNTITLED.to_owned());
		self.path = Some(path);
		self.saved_revision = self.revision;
	}

	fn touch(&mut self) {
		self.revision += 1;
	}

	pub fn channels(&self) -> &[ChannelState] {
		&self.channels
	}

	pub fn channel(&self, index: usize) -> Option<&ChannelState> {
		self.channels.get(index)
	}

	pub fn master_inserts(&self) -> &[EffectState] {
		&self.master_inserts
	}

	pub fn patterns(&self) -> &[Pattern] {
		&self.patterns
	}

	pub fn pattern(&self) -> &Pattern {
		&self.patterns[self.current_pattern.min(self.patterns.len() - 1)]
	}

	pub fn current_pattern_index(&self) -> usize {
		self.current_pattern.min(self.patterns.len() - 1)
	}

	pub fn pattern_steps(&self) -> u32 {
		self.pattern().steps
	}

	pub fn playlist(&self) -> &Playlist {
		&self.playlist
	}

	pub fn mode(&self) -> PlayMode {
		self.mode
	}

	pub fn tempo_bpm(&self) -> f32 {
		self.tempo_bpm
	}

	pub fn master_gain_db(&self) -> f32 {
		self.master_gain_db
	}

	pub fn steps_per_beat(&self) -> u32 {
		self.steps_per_beat
	}

	pub fn beats_per_bar(&self) -> u32 {
		self.beats_per_bar
	}

	pub fn steps_per_bar(&self) -> u32 {
		self.steps_per_beat * self.beats_per_bar
	}

	pub fn sample_rate(&self) -> f32 {
		self.sample_rate
	}

	pub fn max_channels(&self) -> usize {
		self.max_channels
	}

	pub fn default_velocity(&self) -> f32 {
		self.defaults.velocity
	}

	pub fn loop_steps(&self) -> u32 {
		match self.mode {
			PlayMode::Pattern => self.pattern_steps(),
			PlayMode::Song => self.song().steps,
		}
	}

	pub fn song(&self) -> Song {
		compile(
			&self.patterns,
			&self.playlist,
			&self.channels,
			self.steps_per_bar(),
		)
	}

	pub fn selected(&self) -> Option<usize> {
		self.selected.filter(|&index| index < self.channels.len())
	}

	pub fn selected_channel(&self) -> Option<&ChannelState> {
		self.selected().and_then(|index| self.channels.get(index))
	}

	pub fn select(&mut self, index: usize) {
		if index < self.channels.len() {
			self.selected = Some(index);
		}
	}

	pub fn mixer_target(&self) -> MixerTarget {
		match self.mixer_target {
			MixerTarget::Channel(slot) if self.index_of_slot(slot).is_none() => MixerTarget::Master,
			target => target,
		}
	}

	pub fn set_mixer_target(&mut self, target: MixerTarget) {
		self.mixer_target = target;
	}

	pub fn index_of_slot(&self, slot: usize) -> Option<usize> {
		self.channels.iter().position(|channel| channel.slot == slot)
	}

	pub fn set_sample_rate(&mut self, sample_rate: f32) {
		self.sample_rate = sample_rate;
	}

	pub fn set_max_channels(&mut self, max_channels: usize) {
		self.max_channels = max_channels.max(
			self.channels
				.iter()
				.map(|channel| channel.slot + 1)
				.max()
				.unwrap_or(1),
		);
	}

	pub fn set_tempo(&mut self, tempo_bpm: f32, commands: &mut Vec<EngineCommand>) {
		self.tempo_bpm = tempo_bpm;
		commands.push(EngineCommand::SetTempo(tempo_bpm));
		self.touch();
	}

	pub fn set_master_gain_db(&mut self, gain_db: f32, commands: &mut Vec<EngineCommand>) {
		self.master_gain_db = gain_db;
		commands.push(EngineCommand::SetMasterGain(db_to_gain(gain_db)));
		self.touch();
	}

	pub fn set_mode(&mut self, mode: PlayMode, commands: &mut Vec<EngineCommand>) {
		if self.mode != mode {
			self.mode = mode;
			commands.push(EngineCommand::Stop);
			self.sync_sequence(commands);
		}
	}

	pub fn add_pattern(&mut self, commands: &mut Vec<EngineCommand>) -> usize {
		let number = self.patterns.len() + 1;
		let name = (number..)
			.map(|number| format!("Pattern {number}"))
			.find(|name| !self.patterns.iter().any(|pattern| &pattern.name == name))
			.unwrap_or_default();

		self.patterns.push(Pattern::new(
			name,
			self.default_pattern_steps,
			self.patterns.len(),
		));
		self.current_pattern = self.patterns.len() - 1;
		self.touch();
		self.sync_sequence(commands);

		self.current_pattern
	}

	pub fn duplicate_pattern(&mut self, index: usize, commands: &mut Vec<EngineCommand>) {
		if let Some(pattern) = self.patterns.get(index).cloned() {
			let color = self.patterns.len();

			self.patterns.push(Pattern {
				name: format!("{} copy", pattern.name),
				color,
				..pattern
			});
			self.current_pattern = self.patterns.len() - 1;
			self.touch();
			self.sync_sequence(commands);
		}
	}

	pub fn select_pattern(&mut self, index: usize, commands: &mut Vec<EngineCommand>) {
		if index < self.patterns.len() && index != self.current_pattern {
			self.current_pattern = index;
			self.sync_sequence(commands);
		}
	}

	pub fn rename_pattern(&mut self, index: usize, name: String) {
		if let Some(pattern) = self.patterns.get_mut(index) {
			pattern.name = name;
			self.touch();
		}
	}

	pub fn remove_pattern(&mut self, index: usize, commands: &mut Vec<EngineCommand>) {
		if self.patterns.len() <= 1 || index >= self.patterns.len() {
			return;
		}

		self.patterns.remove(index);
		self.playlist.remove_pattern(index);
		self.current_pattern = self.current_pattern.min(self.patterns.len() - 1);
		self.touch();
		self.sync_sequence(commands);
	}

	pub fn set_pattern_steps(&mut self, steps: u32, commands: &mut Vec<EngineCommand>) {
		let index = self.current_pattern_index();
		self.patterns[index].steps = steps.max(1);
		self.touch();
		self.sync_sequence(commands);
	}

	pub fn add_channel(&mut self, kind: InstrumentKind, commands: &mut Vec<EngineCommand>) -> Option<usize> {
		let slot = (0..self.max_channels).find(|slot| self.index_of_slot(*slot).is_none())?;
		let name = self.unique_name(kind.label());

		let channel = ChannelState {
			slot,
			name,
			kind,
			gain_db: 0.0,
			pan: 0.0,
			muted: false,
			solo: false,
			waveform: self.defaults.waveform,
			envelope: self.defaults.envelope,
			drum: if kind.is_drum() {
				self.defaults.drums.for_kind(kind)
			} else {
				DrumParams::default()
			},
			sample: None,
			root_note: self.defaults.root_note,
			inserts: Vec::new(),
		};

		Self::sync_channel(&channel, self.sample_rate, commands);
		self.channels.push(channel);
		self.touch();

		let index = self.channels.len() - 1;
		self.selected = Some(index);

		Some(index)
	}

	pub fn add_sampler(
		&mut self,
		name: &str,
		clip: Arc<AudioClip>,
		commands: &mut Vec<EngineCommand>,
	) -> Option<usize> {
		let index = self.add_channel(InstrumentKind::Sampler, commands)?;
		let unique = self.unique_name(name);
		let channel = &mut self.channels[index];

		channel.name = unique;
		channel.sample = Some(Arc::clone(&clip));
		commands.push(EngineCommand::SetSample {
			slot: channel.slot,
			clip: Some(clip),
		});

		Some(index)
	}

	pub fn remove_channel(&mut self, index: usize, commands: &mut Vec<EngineCommand>) {
		if index >= self.channels.len() {
			return;
		}

		let channel = self.channels.remove(index);
		commands.push(EngineCommand::SetChannel {
			slot: channel.slot,
			kind: None,
		});

		for pattern in &mut self.patterns {
			pattern.remove_slot(channel.slot);
		}

		self.playlist.remove_source(ClipSource::Audio(channel.slot));
		self.selected = match self.selected {
			_ if self.channels.is_empty() => None,
			Some(selected) if selected >= index => Some(selected.saturating_sub(1)),
			other => other,
		};
		self.touch();

		if self.mode == PlayMode::Song {
			self.sync_sequence(commands);
		}
	}

	pub fn rename_channel(&mut self, index: usize, name: String) {
		if let Some(channel) = self.channels.get_mut(index) {
			channel.name = name;
			self.touch();
		}
	}

	fn update_channel(
		&mut self,
		index: usize,
		update: impl FnOnce(&mut ChannelState) -> EngineCommand,
		commands: &mut Vec<EngineCommand>,
	) {
		if let Some(channel) = self.channels.get_mut(index) {
			commands.push(update(channel));
			self.touch();
		}
	}

	pub fn set_gain_db(&mut self, index: usize, gain_db: f32, commands: &mut Vec<EngineCommand>) {
		self.update_channel(
			index,
			|channel| {
				channel.gain_db = gain_db;
				EngineCommand::SetChannelGain {
					slot: channel.slot,
					gain: db_to_gain(gain_db),
				}
			},
			commands,
		);
	}

	pub fn set_pan(&mut self, index: usize, pan: f32, commands: &mut Vec<EngineCommand>) {
		self.update_channel(
			index,
			|channel| {
				channel.pan = pan.clamp(-1.0, 1.0);
				EngineCommand::SetChannelPan {
					slot: channel.slot,
					pan: channel.pan,
				}
			},
			commands,
		);
	}

	pub fn set_muted(&mut self, index: usize, muted: bool, commands: &mut Vec<EngineCommand>) {
		self.update_channel(
			index,
			|channel| {
				channel.muted = muted;
				EngineCommand::SetChannelMute {
					slot: channel.slot,
					muted,
				}
			},
			commands,
		);
	}

	pub fn set_solo(&mut self, index: usize, solo: bool, commands: &mut Vec<EngineCommand>) {
		self.update_channel(
			index,
			|channel| {
				channel.solo = solo;
				EngineCommand::SetChannelSolo {
					slot: channel.slot,
					solo,
				}
			},
			commands,
		);
	}

	pub fn set_waveform(&mut self, index: usize, waveform: Waveform, commands: &mut Vec<EngineCommand>) {
		self.update_channel(
			index,
			|channel| {
				channel.waveform = waveform;
				EngineCommand::SetWaveform {
					slot: channel.slot,
					waveform,
				}
			},
			commands,
		);
	}

	pub fn set_envelope(
		&mut self,
		index: usize,
		envelope: EnvelopeParams,
		commands: &mut Vec<EngineCommand>,
	) {
		self.update_channel(
			index,
			|channel| {
				channel.envelope = envelope;
				EngineCommand::SetEnvelope {
					slot: channel.slot,
					envelope,
				}
			},
			commands,
		);
	}

	pub fn set_drum(&mut self, index: usize, params: DrumParams, commands: &mut Vec<EngineCommand>) {
		self.update_channel(
			index,
			|channel| {
				channel.drum = params;
				EngineCommand::SetDrum {
					slot: channel.slot,
					params,
				}
			},
			commands,
		);
	}

	pub fn set_root_note(&mut self, index: usize, note: u8, commands: &mut Vec<EngineCommand>) {
		self.update_channel(
			index,
			|channel| {
				channel.root_note = note;
				EngineCommand::SetRootNote {
					slot: channel.slot,
					note,
				}
			},
			commands,
		);
	}

	pub fn set_sample(&mut self, index: usize, clip: Arc<AudioClip>, commands: &mut Vec<EngineCommand>) {
		self.update_channel(
			index,
			|channel| {
				channel.sample = Some(Arc::clone(&clip));
				EngineCommand::SetSample {
					slot: channel.slot,
					clip: Some(clip),
				}
			},
			commands,
		);
	}

	fn edit_notes(
		&mut self,
		index: usize,
		edit: impl FnOnce(&mut Vec<Note>, u8, f32),
		commands: &mut Vec<EngineCommand>,
	) {
		let Some(channel) = self.channels.get(index) else {
			return;
		};

		let (slot, root) = (channel.slot, channel.root_note);
		let velocity = self.defaults.velocity;
		let pattern = self.current_pattern_index();

		edit(self.patterns[pattern].notes_mut(slot), root, velocity);
		self.touch();
		self.sync_sequence(commands);
	}

	pub fn toggle_step(&mut self, index: usize, step: u32, commands: &mut Vec<EngineCommand>) {
		self.edit_notes(
			index,
			|notes, root, velocity| {
				if notes.iter().any(|note| note.start == step) {
					notes.retain(|note| note.start != step);
				} else {
					notes.push(Note {
						start: step,
						length: 1,
						key: root,
						velocity,
					});
				}
			},
			commands,
		);
	}

	pub fn set_step(&mut self, index: usize, step: u32, on: bool, commands: &mut Vec<EngineCommand>) {
		let Some(slot) = self.channels.get(index).map(|channel| channel.slot) else {
			return;
		};

		if self.pattern().has_step(slot, step) != on {
			self.toggle_step(index, step, commands);
		}
	}

	pub fn update_note(
		&mut self,
		index: usize,
		note_index: usize,
		note: Note,
		commands: &mut Vec<EngineCommand>,
	) {
		self.edit_notes(
			index,
			|notes, _, _| {
				if let Some(existing) = notes.get_mut(note_index) {
					*existing = note;
				}
			},
			commands,
		);
	}

	pub fn add_note(&mut self, index: usize, note: Note, commands: &mut Vec<EngineCommand>) {
		self.edit_notes(
			index,
			|notes, _, _| {
				notes.retain(|existing| !(existing.key == note.key && existing.start == note.start));
				notes.push(note);
			},
			commands,
		);
	}

	pub fn remove_note(&mut self, index: usize, note_index: usize, commands: &mut Vec<EngineCommand>) {
		self.edit_notes(
			index,
			|notes, _, _| {
				if note_index < notes.len() {
					notes.remove(note_index);
				}
			},
			commands,
		);
	}

	pub fn set_notes(&mut self, index: usize, replacement: &[Note], commands: &mut Vec<EngineCommand>) {
		self.edit_notes(
			index,
			|notes, _, _| {
				notes.clear();
				notes.extend_from_slice(replacement);
			},
			commands,
		);
	}

	pub fn clear_notes(&mut self, index: usize, commands: &mut Vec<EngineCommand>) {
		self.edit_notes(index, |notes, _, _| notes.clear(), commands);
	}

	pub fn source_name(&self, source: ClipSource) -> String {
		match source {
			ClipSource::Pattern(index) => self
				.patterns
				.get(index)
				.map_or_else(|| "Missing pattern".to_owned(), |pattern| pattern.name.clone()),
			ClipSource::Audio(slot) => self.index_of_slot(slot).map_or_else(
				|| "Missing audio".to_owned(),
				|index| self.channels[index].name.clone(),
			),
		}
	}

	pub fn source_length(&self, source: ClipSource) -> u32 {
		match source {
			ClipSource::Pattern(index) => self
				.patterns
				.get(index)
				.map_or(self.steps_per_bar(), |pattern| pattern.steps),
			ClipSource::Audio(slot) => self
				.index_of_slot(slot)
				.and_then(|index| self.channels[index].sample.as_ref())
				.map_or(self.steps_per_bar(), |clip| {
					steps_for_seconds(clip.duration_seconds(), self.tempo_bpm, self.steps_per_beat)
				}),
		}
	}

	pub fn audio_sources(&self) -> impl Iterator<Item = &ChannelState> {
		self.channels.iter().filter(|channel| channel.sample.is_some())
	}

	pub fn add_clip(
		&mut self,
		track: usize,
		start: u32,
		source: ClipSource,
		commands: &mut Vec<EngineCommand>,
	) -> Option<usize> {
		if track >= self.playlist.tracks.len() {
			return None;
		}

		let length = self.source_length(source);
		let index = self.playlist.add(PlaylistClip {
			track,
			start,
			length,
			source,
		});

		self.after_playlist_edit(commands);

		Some(index)
	}

	pub fn move_clip(&mut self, index: usize, track: usize, start: u32, commands: &mut Vec<EngineCommand>) {
		self.playlist.place(index, track, start);
		self.after_playlist_edit(commands);
	}

	pub fn resize_clip(&mut self, index: usize, length: u32, commands: &mut Vec<EngineCommand>) {
		self.playlist.resize(index, length);
		self.after_playlist_edit(commands);
	}

	pub fn remove_clip(&mut self, index: usize, commands: &mut Vec<EngineCommand>) {
		if self.playlist.remove(index).is_some() {
			self.after_playlist_edit(commands);
		}
	}

	pub fn set_track_muted(&mut self, track: usize, muted: bool, commands: &mut Vec<EngineCommand>) {
		if let Some(entry) = self.playlist.tracks.get_mut(track) {
			entry.muted = muted;
			self.after_playlist_edit(commands);
		}
	}

	pub fn rename_track(&mut self, track: usize, name: String) {
		if let Some(entry) = self.playlist.tracks.get_mut(track) {
			entry.name = name;
			self.touch();
		}
	}

	fn after_playlist_edit(&mut self, commands: &mut Vec<EngineCommand>) {
		self.touch();

		if self.mode == PlayMode::Song {
			self.sync_sequence(commands);
		}
	}

	pub fn inserts(&self, target: MixerTarget) -> &[EffectState] {
		match target {
			MixerTarget::Master => &self.master_inserts,
			MixerTarget::Channel(slot) => self
				.channels
				.iter()
				.find(|channel| channel.slot == slot)
				.map_or(&[], |channel| channel.inserts.as_slice()),
		}
	}

	pub fn add_insert(
		&mut self,
		target: MixerTarget,
		kind: EffectKind,
		commands: &mut Vec<EngineCommand>,
	) -> bool {
		let sample_rate = self.sample_rate;
		let Some(chain) = self.inserts_mut(target) else {
			return false;
		};

		if chain.len() >= MAX_INSERTS {
			return false;
		}

		let effect = EffectState::new(kind);
		commands.push(EngineCommand::SetInsert {
			target,
			index: chain.len(),
			unit: Some(effect.build(sample_rate)),
		});
		chain.push(effect);
		self.touch();

		true
	}

	pub fn remove_insert(&mut self, target: MixerTarget, index: usize, commands: &mut Vec<EngineCommand>) {
		let sample_rate = self.sample_rate;
		let Some(chain) = self.inserts_mut(target) else {
			return;
		};

		if index >= chain.len() {
			return;
		}

		chain.remove(index);
		Self::sync_chain(target, chain, sample_rate, commands);
		self.touch();
	}

	pub fn add_plugin_insert(
		&mut self,
		target: MixerTarget,
		reference: PluginReference,
		commands: &mut Vec<EngineCommand>,
	) -> Result<(), String> {
		let sample_rate = self.sample_rate;
		let Some(chain) = self.inserts_mut(target) else {
			return Err("there is no such mixer track".to_owned());
		};

		if chain.len() >= MAX_INSERTS {
			return Err("the effect chain is full".to_owned());
		}

		let effect = EffectState::from_plugin(reference);
		effect.plugin_instance(sample_rate).map_err(str::to_owned)?;
		commands.push(EngineCommand::SetInsert {
			target,
			index: chain.len(),
			unit: Some(effect.build(sample_rate)),
		});
		chain.push(effect);
		self.touch();

		Ok(())
	}

	pub fn move_insert(
		&mut self,
		target: MixerTarget,
		index: usize,
		up: bool,
		commands: &mut Vec<EngineCommand>,
	) {
		let sample_rate = self.sample_rate;
		let Some(chain) = self.inserts_mut(target) else {
			return;
		};

		let other = if up { index.checked_sub(1) } else { Some(index + 1) };

		if let Some(other) = other.filter(|&other| other < chain.len() && index < chain.len()) {
			chain.swap(index, other);
			Self::sync_chain(target, chain, sample_rate, commands);
			self.touch();
		}
	}

	pub fn set_insert_value(
		&mut self,
		target: MixerTarget,
		index: usize,
		param: usize,
		value: f32,
		commands: &mut Vec<EngineCommand>,
	) {
		if let Some(effect) = self.inserts_mut(target).and_then(|chain| chain.get_mut(index)) {
			let value = effect
				.kind
				.params()
				.get(param)
				.map_or(value, |spec| spec.clamp(value));

			effect.values.set(param, value);
			commands.push(EngineCommand::SetInsertValues {
				target,
				index,
				values: effect.values,
			});
			self.touch();
		}
	}

	pub fn set_insert_bypass(
		&mut self,
		target: MixerTarget,
		index: usize,
		bypass: bool,
		commands: &mut Vec<EngineCommand>,
	) {
		if let Some(effect) = self.inserts_mut(target).and_then(|chain| chain.get_mut(index)) {
			effect.bypass = bypass;
			commands.push(EngineCommand::SetInsertBypass {
				target,
				index,
				bypass,
			});
			self.touch();
		}
	}

	pub fn sync_all(&self, commands: &mut Vec<EngineCommand>) {
		commands.push(EngineCommand::SetTempo(self.tempo_bpm));
		commands.push(EngineCommand::SetMasterGain(db_to_gain(self.master_gain_db)));

		for channel in &self.channels {
			Self::sync_channel(channel, self.sample_rate, commands);
		}

		Self::sync_chain(
			MixerTarget::Master,
			&self.master_inserts,
			self.sample_rate,
			commands,
		);
		self.sync_sequence(commands);
	}

	pub fn sync_sequence(&self, commands: &mut Vec<EngineCommand>) {
		let song = (self.mode == PlayMode::Song).then(|| self.song());
		let steps = song.as_ref().map_or(self.pattern_steps(), |song| song.steps);

		commands.push(EngineCommand::SetPatternLength(steps));

		for channel in &self.channels {
			let notes = match &song {
				Some(song) => song.notes(channel.slot),
				None => self.pattern().notes(channel.slot),
			};

			commands.push(EngineCommand::SetNotes {
				slot: channel.slot,
				notes: notes.to_vec().into_boxed_slice(),
			});
		}
	}

	fn inserts_mut(&mut self, target: MixerTarget) -> Option<&mut Vec<EffectState>> {
		match target {
			MixerTarget::Master => Some(&mut self.master_inserts),
			MixerTarget::Channel(slot) => self
				.channels
				.iter_mut()
				.find(|channel| channel.slot == slot)
				.map(|channel| &mut channel.inserts),
		}
	}

	fn unique_name(&self, base: &str) -> String {
		let taken = |name: &str| self.channels.iter().any(|channel| channel.name == name);

		if !taken(base) {
			return base.to_owned();
		}

		(2..)
			.map(|number| format!("{base} {number}"))
			.find(|name| !taken(name))
			.unwrap_or_else(|| base.to_owned())
	}

	pub(super) fn sync_chain(
		target: MixerTarget,
		chain: &[EffectState],
		sample_rate: f32,
		commands: &mut Vec<EngineCommand>,
	) {
		for index in 0..MAX_INSERTS {
			let effect = chain.get(index);

			commands.push(EngineCommand::SetInsert {
				target,
				index,
				unit: effect.map(|effect| effect.build(sample_rate)),
			});

			if let Some(effect) = effect.filter(|effect| effect.bypass) {
				commands.push(EngineCommand::SetInsertBypass {
					target,
					index,
					bypass: effect.bypass,
				});
			}
		}
	}

	pub(super) fn sync_channel(channel: &ChannelState, sample_rate: f32, commands: &mut Vec<EngineCommand>) {
		let slot = channel.slot;

		commands.extend([
			EngineCommand::SetChannel {
				slot,
				kind: Some(channel.kind),
			},
			EngineCommand::SetChannelGain {
				slot,
				gain: db_to_gain(channel.gain_db),
			},
			EngineCommand::SetChannelPan {
				slot,
				pan: channel.pan,
			},
			EngineCommand::SetChannelMute {
				slot,
				muted: channel.muted,
			},
			EngineCommand::SetChannelSolo {
				slot,
				solo: channel.solo,
			},
			EngineCommand::SetWaveform {
				slot,
				waveform: channel.waveform,
			},
			EngineCommand::SetEnvelope {
				slot,
				envelope: channel.envelope,
			},
			EngineCommand::SetDrum {
				slot,
				params: channel.drum,
			},
			EngineCommand::SetRootNote {
				slot,
				note: channel.root_note,
			},
		]);

		if let Some(clip) = &channel.sample {
			commands.push(EngineCommand::SetSample {
				slot,
				clip: Some(Arc::clone(clip)),
			});
		}

		Self::sync_chain(
			MixerTarget::Channel(slot),
			&channel.inserts,
			sample_rate,
			commands,
		);
	}

	pub(super) fn restore(&mut self, revision_saved: bool) {
		self.revision = 0;
		self.saved_revision = if revision_saved { 0 } else { 1 };
	}
}
