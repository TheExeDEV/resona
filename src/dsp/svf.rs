use std::f32::consts::PI;

use serde::{Deserialize, Serialize};

const MAX_CUTOFF_RATIO: f32 = 0.49;
const MIN_Q: f32 = 0.05;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FilterMode {
	#[default]
	LowPass,
	HighPass,
	BandPass,
	Notch,
}

impl FilterMode {
	pub const ALL: [Self; 4] = [Self::LowPass, Self::HighPass, Self::BandPass, Self::Notch];

	pub const fn label(self) -> &'static str {
		match self {
			Self::LowPass => "Low pass",
			Self::HighPass => "High pass",
			Self::BandPass => "Band pass",
			Self::Notch => "Notch",
		}
	}

	pub fn from_index(index: usize) -> Self {
		Self::ALL[index.min(Self::ALL.len() - 1)]
	}
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Svf {
	k: f32,
	a1: f32,
	a2: f32,
	a3: f32,
	ic1eq: f32,
	ic2eq: f32,
}

impl Svf {
	pub fn new(cutoff_hz: f32, q: f32, sample_rate: f32) -> Self {
		let mut filter = Self::default();
		filter.set(cutoff_hz, q, sample_rate);

		filter
	}

	pub fn set(&mut self, cutoff_hz: f32, q: f32, sample_rate: f32) {
		let cutoff = cutoff_hz.clamp(1.0, sample_rate * MAX_CUTOFF_RATIO);
		let g = (PI * cutoff / sample_rate).tan();

		self.k = 1.0 / q.max(MIN_Q);
		self.a1 = 1.0 / (1.0 + g * (g + self.k));
		self.a2 = g * self.a1;
		self.a3 = g * self.a2;
	}

	pub fn reset(&mut self) {
		self.ic1eq = 0.0;
		self.ic2eq = 0.0;
	}

	#[inline]
	pub fn process(&mut self, input: f32, mode: FilterMode) -> f32 {
		let v3 = input - self.ic2eq;
		let v1 = self.a1 * self.ic1eq + self.a2 * v3;
		let v2 = self.ic2eq + self.a2 * self.ic1eq + self.a3 * v3;

		self.ic1eq = 2.0 * v1 - self.ic1eq;
		self.ic2eq = 2.0 * v2 - self.ic2eq;

		match mode {
			FilterMode::LowPass => v2,
			FilterMode::BandPass => v1,
			FilterMode::HighPass => input - self.k * v1 - v2,
			FilterMode::Notch => input - self.k * v1,
		}
	}
}
