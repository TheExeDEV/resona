use std::f32::consts::TAU;

use serde::{Deserialize, Serialize};

use crate::dsp::units::db_to_gain;
use crate::dsp::{Noise, Oscillator, Waveform};

const END_LEVEL: f32 = 0.001;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DrumParams {
	pub tone_start_hz: f32,
	pub tone_end_hz: f32,
	pub pitch_decay_ms: f32,
	pub decay_ms: f32,
	pub noise_mix: f32,
	pub noise_highpass_hz: f32,
	pub bursts: u32,
	pub burst_spacing_ms: f32,
	pub gain_db: f32,
}

impl Default for DrumParams {
	fn default() -> Self {
		Self::kick()
	}
}

impl DrumParams {
	pub fn kick() -> Self {
		Self {
			tone_start_hz: 160.0,
			tone_end_hz: 48.0,
			pitch_decay_ms: 45.0,
			decay_ms: 420.0,
			noise_mix: 0.03,
			noise_highpass_hz: 2_000.0,
			bursts: 1,
			burst_spacing_ms: 0.0,
			gain_db: -3.0,
		}
	}

	pub fn snare() -> Self {
		Self {
			tone_start_hz: 260.0,
			tone_end_hz: 180.0,
			pitch_decay_ms: 30.0,
			decay_ms: 190.0,
			noise_mix: 0.65,
			noise_highpass_hz: 1_200.0,
			bursts: 1,
			burst_spacing_ms: 0.0,
			gain_db: -6.0,
		}
	}

	pub fn hi_hat() -> Self {
		Self {
			tone_start_hz: 8_000.0,
			tone_end_hz: 8_000.0,
			pitch_decay_ms: 1.0,
			decay_ms: 60.0,
			noise_mix: 0.95,
			noise_highpass_hz: 7_000.0,
			bursts: 1,
			burst_spacing_ms: 0.0,
			gain_db: -10.0,
		}
	}

	pub fn clap() -> Self {
		Self {
			tone_start_hz: 1_200.0,
			tone_end_hz: 1_200.0,
			pitch_decay_ms: 1.0,
			decay_ms: 160.0,
			noise_mix: 1.0,
			noise_highpass_hz: 1_000.0,
			bursts: 3,
			burst_spacing_ms: 11.0,
			gain_db: -6.0,
		}
	}
}

#[derive(Clone, Debug)]
pub struct Drum {
	sample_rate: f32,
	params: DrumParams,
	oscillator: Oscillator,
	noise: Noise,
	amp_decay: f32,
	pitch_decay: f32,
	highpass_coefficient: f32,
	gain: f32,
	level: f32,
	pitch_envelope: f32,
	lowpass_state: f32,
	velocity: f32,
	bursts_left: u32,
	burst_spacing: u32,
	burst_countdown: u32,
	active: bool,
}

impl Drum {
	pub fn new(params: DrumParams, sample_rate: f32) -> Self {
		let mut drum = Self {
			sample_rate,
			params,
			oscillator: Oscillator::default(),
			noise: Noise::default(),
			amp_decay: 0.0,
			pitch_decay: 0.0,
			highpass_coefficient: 0.0,
			gain: 1.0,
			level: 0.0,
			pitch_envelope: 0.0,
			lowpass_state: 0.0,
			velocity: 0.0,
			bursts_left: 0,
			burst_spacing: 0,
			burst_countdown: 0,
			active: false,
		};
		drum.set_params(params);

		drum
	}

	pub fn params(&self) -> DrumParams {
		self.params
	}

	pub fn set_params(&mut self, params: DrumParams) {
		let samples = |milliseconds: f32| (milliseconds.max(0.1) * 0.001 * self.sample_rate).max(1.0);
		let cutoff = params.noise_highpass_hz.clamp(10.0, self.sample_rate * 0.45);

		self.params = params;
		self.amp_decay = END_LEVEL.powf(1.0 / samples(params.decay_ms));
		self.pitch_decay = END_LEVEL.powf(1.0 / samples(params.pitch_decay_ms));
		self.highpass_coefficient = 1.0 - (-TAU * cutoff / self.sample_rate).exp();
		self.gain = db_to_gain(params.gain_db);
		self.burst_spacing = samples(params.burst_spacing_ms) as u32;
	}

	pub fn trigger(&mut self, velocity: f32) {
		self.velocity = velocity.clamp(0.0, 1.0);
		self.level = 1.0;
		self.pitch_envelope = 1.0;
		self.bursts_left = self.params.bursts.saturating_sub(1);
		self.burst_countdown = self.burst_spacing;
		self.oscillator.reset();
		self.active = true;
	}

	pub fn is_active(&self) -> bool {
		self.active
	}

	pub fn render(&mut self, output: &mut [f32]) {
		if !self.active {
			return;
		}

		let params = self.params;
		let noise_mix = params.noise_mix.clamp(0.0, 1.0);
		let amplitude = self.velocity * self.gain;

		for sample in output.iter_mut() {
			if self.bursts_left > 0 {
				self.burst_countdown = self.burst_countdown.saturating_sub(1);

				if self.burst_countdown == 0 {
					self.level = 1.0;
					self.bursts_left -= 1;
					self.burst_countdown = self.burst_spacing;
				}
			}

			let frequency =
				params.tone_end_hz + (params.tone_start_hz - params.tone_end_hz) * self.pitch_envelope;
			self.oscillator.set_frequency(frequency, self.sample_rate);

			let tone = self.oscillator.tick(Waveform::Sine);
			let white = self.noise.tick();
			self.lowpass_state += self.highpass_coefficient * (white - self.lowpass_state);
			let noise = white - self.lowpass_state;

			*sample += (tone * (1.0 - noise_mix) + noise * noise_mix) * self.level * amplitude;

			self.level *= self.amp_decay;
			self.pitch_envelope *= self.pitch_decay;

			if self.level < END_LEVEL && self.bursts_left == 0 {
				self.active = false;

				return;
			}
		}
	}
}
