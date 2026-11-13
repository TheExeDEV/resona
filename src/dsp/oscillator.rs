use std::f32::consts::TAU;

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Waveform {
	#[default]
	Sine,
	Triangle,
	Saw,
	Square,
}

impl Waveform {
	pub const ALL: [Self; 4] = [Self::Sine, Self::Triangle, Self::Saw, Self::Square];

	pub const fn label(self) -> &'static str {
		match self {
			Self::Sine => "Sine",
			Self::Triangle => "Triangle",
			Self::Saw => "Saw",
			Self::Square => "Square",
		}
	}
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Oscillator {
	phase: f32,
	increment: f32,
}

impl Oscillator {
	const MAX_INCREMENT: f32 = 0.5;

	pub fn set_frequency(&mut self, frequency_hz: f32, sample_rate: f32) {
		self.increment = (frequency_hz / sample_rate).clamp(0.0, Self::MAX_INCREMENT);
	}

	pub fn reset(&mut self) {
		self.phase = 0.0;
	}

	pub fn phase(&self) -> f32 {
		self.phase
	}

	#[inline]
	pub fn tick(&mut self, waveform: Waveform) -> f32 {
		let phase = self.phase;
		let increment = self.increment;

		let value = match waveform {
			Waveform::Sine => (phase * TAU).sin(),
			Waveform::Triangle => 1.0 - 4.0 * (phase - 0.5).abs(),
			Waveform::Saw => (2.0 * phase - 1.0) - poly_blep(phase, increment),
			Waveform::Square => {
				let naive = if phase < 0.5 { 1.0 } else { -1.0 };
				let falling_edge = (phase + 0.5).fract();

				naive + poly_blep(phase, increment) - poly_blep(falling_edge, increment)
			}
		};

		self.phase += increment;

		if self.phase >= 1.0 {
			self.phase -= 1.0;
		}

		value
	}
}

#[inline]
fn poly_blep(phase: f32, increment: f32) -> f32 {
	if increment <= 0.0 {
		return 0.0;
	}

	if phase < increment {
		let t = phase / increment;

		return t + t - t * t - 1.0;
	}

	if phase > 1.0 - increment {
		let t = (phase - 1.0) / increment;

		return t * t + t + t + 1.0;
	}

	0.0
}
