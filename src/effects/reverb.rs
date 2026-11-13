use super::{ParamSpec, ParamValues};

const ROOM: usize = 0;
const DAMPING: usize = 1;
const WIDTH: usize = 2;
const MIX: usize = 3;

const REFERENCE_RATE: f32 = 44_100.0;
const COMB_TUNING: [usize; 8] = [1116, 1188, 1277, 1356, 1422, 1491, 1557, 1617];
const ALLPASS_TUNING: [usize; 4] = [556, 441, 341, 225];
const STEREO_SPREAD: usize = 23;
const ALLPASS_FEEDBACK: f32 = 0.5;
const INPUT_GAIN: f32 = 0.015;
const ROOM_SCALE: f32 = 0.28;
const ROOM_OFFSET: f32 = 0.7;
const DAMPING_SCALE: f32 = 0.4;

pub(super) const PARAMS: &[ParamSpec] = &[
	ParamSpec::linear("Room", 0.0, 1.0, 0.7, ""),
	ParamSpec::linear("Damping", 0.0, 1.0, 0.5, ""),
	ParamSpec::linear("Width", 0.0, 1.0, 1.0, ""),
	ParamSpec::linear("Mix", 0.0, 1.0, 0.25, ""),
];

#[derive(Clone, Debug)]
struct Comb {
	buffer: Box<[f32]>,
	index: usize,
	store: f32,
}

impl Comb {
	fn new(length: usize) -> Self {
		Self {
			buffer: vec![0.0; length.max(1)].into_boxed_slice(),
			index: 0,
			store: 0.0,
		}
	}

	#[inline]
	fn process(&mut self, input: f32, feedback: f32, damping: f32) -> f32 {
		let output = self.buffer[self.index];

		self.store = output * (1.0 - damping) + self.store * damping;
		self.buffer[self.index] = input + self.store * feedback;
		self.index = (self.index + 1) % self.buffer.len();

		output
	}

	fn clear(&mut self) {
		self.buffer.fill(0.0);
		self.store = 0.0;
	}
}

#[derive(Clone, Debug)]
struct Allpass {
	buffer: Box<[f32]>,
	index: usize,
}

impl Allpass {
	fn new(length: usize) -> Self {
		Self {
			buffer: vec![0.0; length.max(1)].into_boxed_slice(),
			index: 0,
		}
	}

	#[inline]
	fn process(&mut self, input: f32) -> f32 {
		let buffered = self.buffer[self.index];

		self.buffer[self.index] = input + buffered * ALLPASS_FEEDBACK;
		self.index = (self.index + 1) % self.buffer.len();

		buffered - input
	}

	fn clear(&mut self) {
		self.buffer.fill(0.0);
	}
}

#[derive(Clone, Debug)]
struct Tank {
	combs: Vec<Comb>,
	allpasses: Vec<Allpass>,
}

impl Tank {
	fn new(scale: f32, spread: usize) -> Self {
		let length = |tuning: usize| ((tuning + spread) as f32 * scale).round() as usize;

		Self {
			combs: COMB_TUNING
				.iter()
				.map(|&tuning| Comb::new(length(tuning)))
				.collect(),
			allpasses: ALLPASS_TUNING
				.iter()
				.map(|&tuning| Allpass::new(length(tuning)))
				.collect(),
		}
	}

	#[inline]
	fn process(&mut self, input: f32, feedback: f32, damping: f32) -> f32 {
		let mut output = 0.0;

		for comb in &mut self.combs {
			output += comb.process(input, feedback, damping);
		}

		for allpass in &mut self.allpasses {
			output = allpass.process(output);
		}

		output
	}

	fn clear(&mut self) {
		self.combs.iter_mut().for_each(Comb::clear);
		self.allpasses.iter_mut().for_each(Allpass::clear);
	}
}

#[derive(Clone, Debug)]
pub struct Reverb {
	feedback: f32,
	damping: f32,
	wet_direct: f32,
	wet_cross: f32,
	dry: f32,
	left: Tank,
	right: Tank,
}

impl Reverb {
	pub fn new(sample_rate: f32) -> Self {
		let scale = sample_rate / REFERENCE_RATE;

		Self {
			feedback: 0.0,
			damping: 0.0,
			wet_direct: 0.0,
			wet_cross: 0.0,
			dry: 1.0,
			left: Tank::new(scale, 0),
			right: Tank::new(scale, STEREO_SPREAD),
		}
	}

	pub fn apply(&mut self, values: &ParamValues) {
		let width = values.get(WIDTH);
		let mix = values.get(MIX);

		self.feedback = values.get(ROOM) * ROOM_SCALE + ROOM_OFFSET;
		self.damping = values.get(DAMPING) * DAMPING_SCALE;
		self.wet_direct = mix * (1.0 + width) * 0.5;
		self.wet_cross = mix * (1.0 - width) * 0.5;
		self.dry = 1.0 - mix;
	}

	pub fn reset(&mut self) {
		self.left.clear();
		self.right.clear();
	}

	pub fn process(&mut self, left: &mut [f32], right: &mut [f32]) {
		for (left_sample, right_sample) in left.iter_mut().zip(right.iter_mut()) {
			let input = (*left_sample + *right_sample) * INPUT_GAIN;
			let wet_left = self.left.process(input, self.feedback, self.damping);
			let wet_right = self.right.process(input, self.feedback, self.damping);

			*left_sample = *left_sample * self.dry + wet_left * self.wet_direct + wet_right * self.wet_cross;
			*right_sample =
				*right_sample * self.dry + wet_right * self.wet_direct + wet_left * self.wet_cross;
		}
	}
}
