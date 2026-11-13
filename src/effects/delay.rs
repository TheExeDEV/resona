use super::{ParamSpec, ParamValues};
use crate::dsp::DelayLine;

const TIME: usize = 0;
const FEEDBACK: usize = 1;
const MIX: usize = 2;
const PING_PONG: usize = 3;
const MAX_TIME_MS: f32 = 2_000.0;

pub(super) const PARAMS: &[ParamSpec] = &[
	ParamSpec::logarithmic("Time", 1.0, MAX_TIME_MS, 375.0, "ms"),
	ParamSpec::linear("Feedback", 0.0, 0.95, 0.4, ""),
	ParamSpec::linear("Mix", 0.0, 1.0, 0.3, ""),
	ParamSpec::choice("Mode", &["Stereo", "Ping-pong"], 0),
];

#[derive(Clone, Debug)]
pub struct Delay {
	sample_rate: f32,
	delay_samples: f32,
	feedback: f32,
	mix: f32,
	ping_pong: bool,
	left: DelayLine,
	right: DelayLine,
}

impl Delay {
	pub fn new(sample_rate: f32) -> Self {
		let capacity = (MAX_TIME_MS * 0.001 * sample_rate).ceil() as usize;

		Self {
			sample_rate,
			delay_samples: 1.0,
			feedback: 0.0,
			mix: 0.0,
			ping_pong: false,
			left: DelayLine::new(capacity),
			right: DelayLine::new(capacity),
		}
	}

	pub fn apply(&mut self, values: &ParamValues) {
		self.delay_samples = values.get(TIME) * 0.001 * self.sample_rate;
		self.feedback = values.get(FEEDBACK);
		self.mix = values.get(MIX);
		self.ping_pong = values.get(PING_PONG) >= 0.5;
	}

	pub fn reset(&mut self) {
		self.left.clear();
		self.right.clear();
	}

	pub fn process(&mut self, left: &mut [f32], right: &mut [f32]) {
		let (wet, dry) = (self.mix, 1.0 - self.mix);

		for (left_sample, right_sample) in left.iter_mut().zip(right.iter_mut()) {
			let delayed_left = self.left.read(self.delay_samples);
			let delayed_right = self.right.read(self.delay_samples);

			if self.ping_pong {
				let mono = (*left_sample + *right_sample) * 0.5;
				self.left.write(mono + delayed_right * self.feedback);
				self.right.write(delayed_left * self.feedback);
			} else {
				self.left.write(*left_sample + delayed_left * self.feedback);
				self.right.write(*right_sample + delayed_right * self.feedback);
			}

			*left_sample = *left_sample * dry + delayed_left * wet;
			*right_sample = *right_sample * dry + delayed_right * wet;
		}
	}
}
