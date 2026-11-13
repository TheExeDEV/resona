use super::{ParamSpec, ParamValues};
use crate::dsp::units::db_to_gain;

const DRIVE: usize = 0;
const MIX: usize = 1;
const OUTPUT: usize = 2;

pub(super) const PARAMS: &[ParamSpec] = &[
	ParamSpec::linear("Drive", 0.0, 36.0, 12.0, "dB"),
	ParamSpec::linear("Mix", 0.0, 1.0, 1.0, ""),
	ParamSpec::linear("Output", -24.0, 6.0, -6.0, "dB"),
];

#[derive(Clone, Debug)]
pub struct Distortion {
	drive: f32,
	mix: f32,
	output: f32,
}

impl Distortion {
	pub fn new() -> Self {
		Self {
			drive: 1.0,
			mix: 1.0,
			output: 1.0,
		}
	}

	pub fn apply(&mut self, values: &ParamValues) {
		self.drive = db_to_gain(values.get(DRIVE));
		self.mix = values.get(MIX);
		self.output = db_to_gain(values.get(OUTPUT));
	}

	pub fn process(&mut self, left: &mut [f32], right: &mut [f32]) {
		let (wet, dry) = (self.mix, 1.0 - self.mix);

		for sample in left.iter_mut().chain(right.iter_mut()) {
			let shaped = (*sample * self.drive).tanh();

			*sample = (shaped * wet + *sample * dry) * self.output;
		}
	}
}

impl Default for Distortion {
	fn default() -> Self {
		Self::new()
	}
}
