use super::{ParamSpec, ParamValues};
use crate::dsp::units::{db_to_gain, gain_to_db};

const THRESHOLD: usize = 0;
const RATIO: usize = 1;
const ATTACK: usize = 2;
const RELEASE: usize = 3;
const MAKEUP: usize = 4;

pub(super) const PARAMS: &[ParamSpec] = &[
	ParamSpec::linear("Threshold", -60.0, 0.0, -18.0, "dB"),
	ParamSpec::logarithmic("Ratio", 1.0, 20.0, 4.0, ":1"),
	ParamSpec::logarithmic("Attack", 0.1, 100.0, 10.0, "ms"),
	ParamSpec::logarithmic("Release", 10.0, 1_000.0, 120.0, "ms"),
	ParamSpec::linear("Makeup", 0.0, 24.0, 0.0, "dB"),
];

#[derive(Clone, Debug)]
pub struct Compressor {
	sample_rate: f32,
	threshold_db: f32,
	slope: f32,
	attack: f32,
	release: f32,
	makeup: f32,
	reduction_db: f32,
}

impl Compressor {
	pub fn new(sample_rate: f32) -> Self {
		Self {
			sample_rate,
			threshold_db: 0.0,
			slope: 0.0,
			attack: 0.0,
			release: 0.0,
			makeup: 1.0,
			reduction_db: 0.0,
		}
	}

	pub fn apply(&mut self, values: &ParamValues) {
		self.threshold_db = values.get(THRESHOLD);
		self.slope = 1.0 - 1.0 / values.get(RATIO).max(1.0);
		self.attack = smoothing(values.get(ATTACK), self.sample_rate);
		self.release = smoothing(values.get(RELEASE), self.sample_rate);
		self.makeup = db_to_gain(values.get(MAKEUP));
	}

	pub fn reset(&mut self) {
		self.reduction_db = 0.0;
	}

	pub fn gain_reduction_db(&self) -> f32 {
		self.reduction_db
	}

	pub fn process(&mut self, left: &mut [f32], right: &mut [f32]) {
		for (left_sample, right_sample) in left.iter_mut().zip(right.iter_mut()) {
			let level_db = gain_to_db(left_sample.abs().max(right_sample.abs()));
			let target = (level_db - self.threshold_db).max(0.0) * self.slope;
			let coefficient = if target > self.reduction_db {
				self.attack
			} else {
				self.release
			};

			self.reduction_db = target + (self.reduction_db - target) * coefficient;

			let gain = db_to_gain(-self.reduction_db) * self.makeup;
			*left_sample *= gain;
			*right_sample *= gain;
		}
	}
}

fn smoothing(milliseconds: f32, sample_rate: f32) -> f32 {
	(-1.0 / (milliseconds.max(0.01) * 0.001 * sample_rate)).exp()
}
