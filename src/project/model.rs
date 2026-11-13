use std::sync::Arc;

use super::{ChannelState, EffectState};
use crate::config::{DrumKitSettings, Settings};
use crate::dsp::units::db_to_gain;
use crate::dsp::{EnvelopeParams, Waveform};
use crate::effects::EffectKind;
use crate::engine::{EngineCommand, MAX_INSERTS, MixerTarget, Note};
use crate::instruments::{DrumParams, InstrumentKind};
use crate::sound::AudioClip;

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

#[derive(Debug)]
pub struct Project {
	channels: Vec<ChannelState>,
	master_inserts: Vec<EffectState>,
	pattern_steps: u32,
	steps_per_beat: u32,
	max_channels: usize,
	sample_rate: f32,
	selected: Option<usize>,
	mixer_target: MixerTarget,
	defaults: ChannelDefaults,
}

impl Project {
	pub fn new(
		defaults: ChannelDefaults,
		pattern_steps: u32,
		steps_per_beat: u32,
		max_channels: usize,
		sample_rate: f32,
	) -> Self {
		Self {
			channels: Vec::new(),
			master_inserts: Vec::new(),
			pattern_steps: pattern_steps.max(1),
			steps_per_beat: steps_per_beat.max(1),
			max_channels: max_channels.max(1),
			sample_rate,
			selected: None,
			mixer_target: MixerTarget::Master,
			defaults,
		}
	}

	pub fn from_settings(
		settings: &Settings,
		max_channels: usize,
		sample_rate: f32,
		commands: &mut Vec<EngineCommand>,
	) -> Self {
		let mut project = Self::new(
			ChannelDefaults::from_settings(settings),
			settings.sequencer.pattern_steps,
			settings.sequencer.steps_per_beat,
			max_channels,
			sample_rate,
		);

		project.reset(&settings.project.default_channels, commands);

		project
	}

	pub fn reset(&mut self, kinds: &[InstrumentKind], commands: &mut Vec<EngineCommand>) {
		while !self.channels.is_empty() {
			self.remove_channel(0, commands);
		}

		self.master_inserts.clear();
		Self::sync_chain(
			MixerTarget::Master,
			&self.master_inserts,
			self.sample_rate,
			commands,
		);

		for &kind in kinds {
			self.add_channel(kind, commands);
		}

		self.selected = (!self.channels.is_empty()).then_some(0);
		self.mixer_target = MixerTarget::Master;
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

	pub fn pattern_steps(&self) -> u32 {
		self.pattern_steps
	}

	pub fn steps_per_beat(&self) -> u32 {
		self.steps_per_beat
	}

	pub fn sample_rate(&self) -> f32 {
		self.sample_rate
	}

	pub fn default_velocity(&self) -> f32 {
		self.defaults.velocity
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
			MixerTarget::Channel(slot) if !self.channels.iter().any(|channel| channel.slot == slot) => {
				MixerTarget::Master
			}
			target => target,
		}
	}

	pub fn set_mixer_target(&mut self, target: MixerTarget) {
		self.mixer_target = target;
	}

	pub fn index_of_slot(&self, slot: usize) -> Option<usize> {
		self.channels.iter().position(|channel| channel.slot == slot)
	}

	pub fn add_channel(&mut self, kind: InstrumentKind, commands: &mut Vec<EngineCommand>) -> Option<usize> {
		let slot =
			(0..self.max_channels).find(|slot| !self.channels.iter().any(|channel| channel.slot == *slot))?;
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
			notes: Vec::new(),
			inserts: Vec::new(),
		};

		Self::sync_channel(&channel, self.sample_rate, commands);
		self.channels.push(channel);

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

		self.selected = match self.selected {
			_ if self.channels.is_empty() => None,
			Some(selected) if selected >= index => Some(selected.saturating_sub(1)),
			other => other,
		};
	}

	pub fn rename_channel(&mut self, index: usize, name: String) {
		if let Some(channel) = self.channels.get_mut(index) {
			channel.name = name;
		}
	}

	pub fn set_gain_db(&mut self, index: usize, gain_db: f32, commands: &mut Vec<EngineCommand>) {
		if let Some(channel) = self.channels.get_mut(index) {
			channel.gain_db = gain_db;
			commands.push(EngineCommand::SetChannelGain {
				slot: channel.slot,
				gain: db_to_gain(gain_db),
			});
		}
	}

	pub fn set_pan(&mut self, index: usize, pan: f32, commands: &mut Vec<EngineCommand>) {
		if let Some(channel) = self.channels.get_mut(index) {
			channel.pan = pan.clamp(-1.0, 1.0);
			commands.push(EngineCommand::SetChannelPan {
				slot: channel.slot,
				pan: channel.pan,
			});
		}
	}

	pub fn set_muted(&mut self, index: usize, muted: bool, commands: &mut Vec<EngineCommand>) {
		if let Some(channel) = self.channels.get_mut(index) {
			channel.muted = muted;
			commands.push(EngineCommand::SetChannelMute {
				slot: channel.slot,
				muted,
			});
		}
	}

	pub fn set_solo(&mut self, index: usize, solo: bool, commands: &mut Vec<EngineCommand>) {
		if let Some(channel) = self.channels.get_mut(index) {
			channel.solo = solo;
			commands.push(EngineCommand::SetChannelSolo {
				slot: channel.slot,
				solo,
			});
		}
	}

	pub fn set_waveform(&mut self, index: usize, waveform: Waveform, commands: &mut Vec<EngineCommand>) {
		if let Some(channel) = self.channels.get_mut(index) {
			channel.waveform = waveform;
			commands.push(EngineCommand::SetWaveform {
				slot: channel.slot,
				waveform,
			});
		}
	}

	pub fn set_envelope(
		&mut self,
		index: usize,
		envelope: EnvelopeParams,
		commands: &mut Vec<EngineCommand>,
	) {
		if let Some(channel) = self.channels.get_mut(index) {
			channel.envelope = envelope;
			commands.push(EngineCommand::SetEnvelope {
				slot: channel.slot,
				envelope,
			});
		}
	}

	pub fn set_drum(&mut self, index: usize, params: DrumParams, commands: &mut Vec<EngineCommand>) {
		if let Some(channel) = self.channels.get_mut(index) {
			channel.drum = params;
			commands.push(EngineCommand::SetDrum {
				slot: channel.slot,
				params,
			});
		}
	}

	pub fn set_root_note(&mut self, index: usize, note: u8, commands: &mut Vec<EngineCommand>) {
		if let Some(channel) = self.channels.get_mut(index) {
			channel.root_note = note;
			commands.push(EngineCommand::SetRootNote {
				slot: channel.slot,
				note,
			});
		}
	}

	pub fn set_sample(&mut self, index: usize, clip: Arc<AudioClip>, commands: &mut Vec<EngineCommand>) {
		if let Some(channel) = self.channels.get_mut(index) {
			channel.sample = Some(Arc::clone(&clip));
			commands.push(EngineCommand::SetSample {
				slot: channel.slot,
				clip: Some(clip),
			});
		}
	}

	pub fn set_pattern_steps(&mut self, steps: u32, commands: &mut Vec<EngineCommand>) {
		self.pattern_steps = steps.max(1);
		commands.push(EngineCommand::SetPatternLength(self.pattern_steps));
	}

	pub fn toggle_step(&mut self, index: usize, step: u32, commands: &mut Vec<EngineCommand>) {
		let velocity = self.defaults.velocity;

		let Some(channel) = self.channels.get_mut(index) else {
			return;
		};

		if channel.has_step(step) {
			channel.notes.retain(|note| note.start != step);
		} else {
			channel.notes.push(Note {
				start: step,
				length: 1,
				key: channel.root_note,
				velocity,
			});
		}

		Self::sync_notes(channel, commands);
	}

	pub fn add_note(&mut self, index: usize, note: Note, commands: &mut Vec<EngineCommand>) {
		if let Some(channel) = self.channels.get_mut(index) {
			channel
				.notes
				.retain(|existing| !(existing.key == note.key && existing.start == note.start));
			channel.notes.push(note);
			Self::sync_notes(channel, commands);
		}
	}

	pub fn remove_note(&mut self, index: usize, note_index: usize, commands: &mut Vec<EngineCommand>) {
		if let Some(channel) = self.channels.get_mut(index)
			&& note_index < channel.notes.len()
		{
			channel.notes.remove(note_index);
			Self::sync_notes(channel, commands);
		}
	}

	pub fn clear_notes(&mut self, index: usize, commands: &mut Vec<EngineCommand>) {
		if let Some(channel) = self.channels.get_mut(index) {
			channel.notes.clear();
			Self::sync_notes(channel, commands);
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
		}
	}

	pub fn sync_all(&self, commands: &mut Vec<EngineCommand>) {
		commands.push(EngineCommand::SetPatternLength(self.pattern_steps));

		for channel in &self.channels {
			Self::sync_channel(channel, self.sample_rate, commands);
		}

		Self::sync_chain(
			MixerTarget::Master,
			&self.master_inserts,
			self.sample_rate,
			commands,
		);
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

	fn sync_notes(channel: &ChannelState, commands: &mut Vec<EngineCommand>) {
		commands.push(EngineCommand::SetNotes {
			slot: channel.slot,
			notes: channel.notes.clone().into_boxed_slice(),
		});
	}

	fn sync_chain(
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

	fn sync_channel(channel: &ChannelState, sample_rate: f32, commands: &mut Vec<EngineCommand>) {
		let slot = channel.slot;

		commands.push(EngineCommand::SetChannel {
			slot,
			kind: Some(channel.kind),
		});
		commands.push(EngineCommand::SetChannelGain {
			slot,
			gain: db_to_gain(channel.gain_db),
		});
		commands.push(EngineCommand::SetChannelPan {
			slot,
			pan: channel.pan,
		});
		commands.push(EngineCommand::SetChannelMute {
			slot,
			muted: channel.muted,
		});
		commands.push(EngineCommand::SetChannelSolo {
			slot,
			solo: channel.solo,
		});
		commands.push(EngineCommand::SetWaveform {
			slot,
			waveform: channel.waveform,
		});
		commands.push(EngineCommand::SetEnvelope {
			slot,
			envelope: channel.envelope,
		});
		commands.push(EngineCommand::SetDrum {
			slot,
			params: channel.drum,
		});
		commands.push(EngineCommand::SetRootNote {
			slot,
			note: channel.root_note,
		});

		if let Some(clip) = &channel.sample {
			commands.push(EngineCommand::SetSample {
				slot,
				clip: Some(Arc::clone(clip)),
			});
		}

		Self::sync_notes(channel, commands);
		Self::sync_chain(
			MixerTarget::Channel(slot),
			&channel.inserts,
			sample_rate,
			commands,
		);
	}
}
