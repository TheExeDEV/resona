use std::sync::Arc;

use super::InsertChain;
use super::note::Note;
use crate::dsp::pan::pan_gains;
use crate::dsp::{EnvelopeParams, SmoothedValue, Waveform};
use crate::instruments::{Drum, DrumParams, InstrumentKind, Sampler, Synth, SynthConfig};
use crate::sound::AudioClip;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChannelConfig {
	pub synth: SynthConfig,
	pub sampler_voices: usize,
	pub sampler_release_ms: f32,
	pub max_block_frames: usize,
	pub gain_ramp_samples: u32,
}

#[derive(Debug)]
pub struct Channel {
	kind: Option<InstrumentKind>,
	synth: Synth,
	drum: Drum,
	sampler: Sampler,
	gain: SmoothedValue,
	pan: SmoothedValue,
	muted: bool,
	solo: bool,
	pub(super) inserts: InsertChain,
	notes: Box<[Note]>,
	left: Box<[f32]>,
	right: Box<[f32]>,
}

impl Channel {
	pub fn new(config: &ChannelConfig) -> Self {
		let sample_rate = config.synth.sample_rate;

		Self {
			kind: None,
			synth: Synth::new(config.synth),
			drum: Drum::new(DrumParams::default(), sample_rate),
			sampler: Sampler::new(sample_rate, config.sampler_voices, config.sampler_release_ms),
			gain: SmoothedValue::new(1.0, config.gain_ramp_samples),
			pan: SmoothedValue::new(0.0, config.gain_ramp_samples),
			muted: false,
			solo: false,
			inserts: InsertChain::default(),
			notes: Box::new([]),
			left: vec![0.0; config.max_block_frames].into_boxed_slice(),
			right: vec![0.0; config.max_block_frames].into_boxed_slice(),
		}
	}

	pub fn kind(&self) -> Option<InstrumentKind> {
		self.kind
	}

	pub fn is_active(&self) -> bool {
		self.kind.is_some()
	}

	pub fn is_solo(&self) -> bool {
		self.kind.is_some() && self.solo
	}

	pub fn active_voices(&self) -> usize {
		match self.kind {
			Some(InstrumentKind::Synth) => self.synth.active_voices(),
			Some(InstrumentKind::Sampler) => self.sampler.active_voices(),
			Some(_) => usize::from(self.drum.is_active()),
			None => 0,
		}
	}

	pub fn set_kind(&mut self, kind: Option<InstrumentKind>) {
		self.all_notes_off();
		self.kind = kind;
		self.muted = false;
		self.solo = false;
		self.gain.set_immediate(1.0);
		self.pan.set_immediate(0.0);
	}

	pub fn set_gain(&mut self, gain: f32) {
		self.gain.set_target(gain.max(0.0));
	}

	pub fn set_pan(&mut self, pan: f32) {
		self.pan.set_target(pan.clamp(-1.0, 1.0));
	}

	pub fn set_muted(&mut self, muted: bool) {
		self.muted = muted;
	}

	pub fn set_solo(&mut self, solo: bool) {
		self.solo = solo;
	}

	pub fn set_waveform(&mut self, waveform: Waveform) {
		self.synth.set_waveform(waveform);
	}

	pub fn set_envelope(&mut self, envelope: EnvelopeParams) {
		self.synth.set_envelope(envelope);
	}

	pub fn set_drum(&mut self, params: DrumParams) {
		self.drum.set_params(params);
	}

	pub fn set_sample(&mut self, clip: Option<Arc<AudioClip>>) -> Option<Arc<AudioClip>> {
		self.sampler.set_clip(clip)
	}

	pub fn set_root_note(&mut self, note: u8) {
		self.sampler.set_root_note(note);
	}

	pub fn replace_notes(&mut self, notes: Box<[Note]>) -> Box<[Note]> {
		std::mem::replace(&mut self.notes, notes)
	}

	pub fn note_on(&mut self, note: u8, velocity: f32) {
		match self.kind {
			Some(InstrumentKind::Synth) => self.synth.note_on(note, velocity),
			Some(InstrumentKind::Sampler) => self.sampler.note_on(note, velocity),
			Some(_) => self.drum.trigger(velocity),
			None => {}
		}
	}

	pub fn note_off(&mut self, note: u8) {
		match self.kind {
			Some(InstrumentKind::Synth) => self.synth.note_off(note),
			Some(InstrumentKind::Sampler) => self.sampler.note_off(note),
			_ => {}
		}
	}

	pub fn all_notes_off(&mut self) {
		self.synth.all_notes_off();
		self.sampler.all_notes_off();
	}

	pub fn trigger_step(&mut self, step: u32, pattern_steps: u32) {
		if self.kind.is_none() || pattern_steps == 0 {
			return;
		}

		for index in 0..self.notes.len() {
			let note = self.notes[index];

			if note.end() % pattern_steps == step && note.start != step {
				self.note_off(note.key);
			}
		}

		for index in 0..self.notes.len() {
			let note = self.notes[index];

			if note.start == step {
				self.note_off(note.key);
				self.note_on(note.key, note.velocity);
			}
		}
	}

	pub fn render_into(&mut self, bus_left: &mut [f32], bus_right: &mut [f32], audible: bool) -> f32 {
		let frames = bus_left.len().min(self.left.len());
		let left = &mut self.left[..frames];
		let right = &mut self.right[..frames];

		left.fill(0.0);
		right.fill(0.0);

		match self.kind {
			Some(InstrumentKind::Synth) => {
				self.synth.render(left);
				right.copy_from_slice(left);
			}
			Some(InstrumentKind::Sampler) => self.sampler.render(left, right),
			Some(_) => {
				self.drum.render(left);
				right.copy_from_slice(left);
			}
			None => return 0.0,
		}

		self.inserts.process(left, right);

		let audible_gain = if audible && !self.muted { 1.0 } else { 0.0 };
		let mut peak: f32 = 0.0;

		for index in 0..frames {
			let gain = self.gain.tick() * audible_gain;
			let (pan_left, pan_right) = pan_gains(self.pan.tick());
			let left_value = left[index] * gain * pan_left * std::f32::consts::SQRT_2;
			let right_value = right[index] * gain * pan_right * std::f32::consts::SQRT_2;

			bus_left[index] += left_value;
			bus_right[index] += right_value;
			peak = peak.max(left_value.abs()).max(right_value.abs());
		}

		peak
	}
}
