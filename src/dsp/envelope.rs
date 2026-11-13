use std::ops::RangeInclusive;

use serde::{Deserialize, Serialize};

pub const ENVELOPE_TIME_RANGE: RangeInclusive<f32> = 0.0..=10.0;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct EnvelopeParams {
	pub attack_seconds: f32,
	pub decay_seconds: f32,
	pub sustain_level: f32,
	pub release_seconds: f32,
}

impl Default for EnvelopeParams {
	fn default() -> Self {
		Self {
			attack_seconds: 0.005,
			decay_seconds: 0.15,
			sustain_level: 0.7,
			release_seconds: 0.25,
		}
	}
}

impl EnvelopeParams {
	pub const TIME_RANGE: RangeInclusive<f32> = ENVELOPE_TIME_RANGE;

	pub fn sanitized(self) -> Self {
		let defaults = Self::default();
		let time = |value: f32, fallback: f32| {
			if value.is_finite() {
				value.clamp(*Self::TIME_RANGE.start(), *Self::TIME_RANGE.end())
			} else {
				fallback
			}
		};

		Self {
			attack_seconds: time(self.attack_seconds, defaults.attack_seconds),
			decay_seconds: time(self.decay_seconds, defaults.decay_seconds),
			sustain_level: if self.sustain_level.is_finite() {
				self.sustain_level.clamp(0.0, 1.0)
			} else {
				defaults.sustain_level
			},
			release_seconds: time(self.release_seconds, defaults.release_seconds),
		}
	}
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum EnvelopeStage {
	#[default]
	Idle,
	Attack,
	Decay,
	Sustain,
	Release,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Envelope {
	stage: EnvelopeStage,
	level: f32,
	sustain_level: f32,
	attack_step: f32,
	decay_step: f32,
	release_samples: f32,
	release_step: f32,
}

impl Envelope {
	pub fn new(params: &EnvelopeParams, sample_rate: f32) -> Self {
		let mut envelope = Self::default();
		envelope.configure(params, sample_rate);

		envelope
	}

	pub fn configure(&mut self, params: &EnvelopeParams, sample_rate: f32) {
		let params = params.sanitized();

		self.sustain_level = params.sustain_level;
		self.attack_step = 1.0 / samples(params.attack_seconds, sample_rate);
		self.decay_step = (1.0 - params.sustain_level) / samples(params.decay_seconds, sample_rate);
		self.release_samples = samples(params.release_seconds, sample_rate);
	}

	pub fn note_on(&mut self) {
		self.stage = EnvelopeStage::Attack;
	}

	pub fn note_off(&mut self) {
		if self.stage == EnvelopeStage::Idle {
			return;
		}

		self.stage = EnvelopeStage::Release;
		self.release_step = self.level / self.release_samples;
	}

	pub fn reset(&mut self) {
		self.stage = EnvelopeStage::Idle;
		self.level = 0.0;
	}

	pub fn stage(&self) -> EnvelopeStage {
		self.stage
	}

	pub fn level(&self) -> f32 {
		self.level
	}

	pub fn is_active(&self) -> bool {
		self.stage != EnvelopeStage::Idle
	}

	#[inline]
	pub fn tick(&mut self) -> f32 {
		match self.stage {
			EnvelopeStage::Idle => {}
			EnvelopeStage::Attack => {
				self.level += self.attack_step;

				if self.level >= 1.0 {
					self.level = 1.0;
					self.stage = EnvelopeStage::Decay;
				}
			}
			EnvelopeStage::Decay => {
				self.level -= self.decay_step;

				if self.level <= self.sustain_level {
					self.level = self.sustain_level;
					self.stage = if self.sustain_level > 0.0 {
						EnvelopeStage::Sustain
					} else {
						EnvelopeStage::Idle
					};
				}
			}
			EnvelopeStage::Sustain => self.level = self.sustain_level,
			EnvelopeStage::Release => {
				self.level -= self.release_step;

				if self.level <= 0.0 {
					self.reset();
				}
			}
		}

		self.level
	}
}

fn samples(seconds: f32, sample_rate: f32) -> f32 {
	(seconds * sample_rate).max(1.0)
}
