use super::{ParamSpec, ParamValues};
use crate::dsp::{FilterMode, Svf};

const MODE: usize = 0;
const CUTOFF: usize = 1;
const RESONANCE: usize = 2;
const MIX: usize = 3;

pub(super) const PARAMS: &[ParamSpec] = &[
	ParamSpec::choice("Mode", &["Low pass", "High pass", "Band pass", "Notch"], 0),
	ParamSpec::logarithmic("Cutoff", 20.0, 20_000.0, 2_000.0, "Hz"),
	ParamSpec::logarithmic("Resonance", 0.3, 12.0, 0.707, ""),
	ParamSpec::linear("Mix", 0.0, 1.0, 1.0, ""),
];

#[derive(Clone, Debug)]
pub struct Filter {
	sample_rate: f32,
	mode: FilterMode,
	mix: f32,
	left: Svf,
	right: Svf,
}

impl Filter {
	pub fn new(sample_rate: f32) -> Self {
		Self {
			sample_rate,
			mode: FilterMode::LowPass,
			mix: 1.0,
			left: Svf::default(),
			right: Svf::default(),
		}
	}

	pub fn apply(&mut self, values: &ParamValues) {
		self.mode = FilterMode::from_index(values.get(MODE) as usize);
		self.mix = values.get(MIX);
		self.left
			.set(values.get(CUTOFF), values.get(RESONANCE), self.sample_rate);
		self.right
			.set(values.get(CUTOFF), values.get(RESONANCE), self.sample_rate);
	}

	pub fn reset(&mut self) {
		self.left.reset();
		self.right.reset();
	}

	pub fn process(&mut self, left: &mut [f32], right: &mut [f32]) {
		let (wet, dry) = (self.mix, 1.0 - self.mix);

		for (left_sample, right_sample) in left.iter_mut().zip(right.iter_mut()) {
			*left_sample = self.left.process(*left_sample, self.mode) * wet + *left_sample * dry;
			*right_sample = self.right.process(*right_sample, self.mode) * wet + *right_sample * dry;
		}
	}
}
