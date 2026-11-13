use super::{EqBand, ParamSpec, ParamValues};
use crate::dsp::{Biquad, BiquadShape};

const LOW_GAIN: usize = 0;
const LOW_FREQUENCY: usize = 1;
const MID_GAIN: usize = 2;
const MID_FREQUENCY: usize = 3;
const MID_Q: usize = 4;
const HIGH_GAIN: usize = 5;
const HIGH_FREQUENCY: usize = 6;
const SHELF_Q: f32 = 0.707;

pub(super) const PARAMS: &[ParamSpec] = &[
	ParamSpec::linear("Low", -18.0, 18.0, 0.0, "dB"),
	ParamSpec::logarithmic("Low freq", 20.0, 500.0, 120.0, "Hz"),
	ParamSpec::linear("Mid", -18.0, 18.0, 0.0, "dB"),
	ParamSpec::logarithmic("Mid freq", 200.0, 8_000.0, 1_000.0, "Hz"),
	ParamSpec::logarithmic("Mid Q", 0.3, 8.0, 1.0, ""),
	ParamSpec::linear("High", -18.0, 18.0, 0.0, "dB"),
	ParamSpec::logarithmic("High freq", 2_000.0, 20_000.0, 8_000.0, "Hz"),
];

pub(super) const BANDS: &[EqBand] = &[
	EqBand {
		label: "L",
		frequency: LOW_FREQUENCY,
		gain: Some(LOW_GAIN),
		q: None,
	},
	EqBand {
		label: "M",
		frequency: MID_FREQUENCY,
		gain: Some(MID_GAIN),
		q: Some(MID_Q),
	},
	EqBand {
		label: "H",
		frequency: HIGH_FREQUENCY,
		gain: Some(HIGH_GAIN),
		q: None,
	},
];

pub(super) fn response_curve(values: &ParamValues, frequencies: &[f32], sample_rate: f32) -> Vec<f32> {
	let mut equalizer = Equalizer::new(sample_rate);
	equalizer.apply(values);

	frequencies
		.iter()
		.map(|&frequency| {
			equalizer.bands[0]
				.iter()
				.map(|band| band.response_db(frequency, sample_rate))
				.sum()
		})
		.collect()
}

#[derive(Clone, Debug)]
pub struct Equalizer {
	sample_rate: f32,
	bands: [[Biquad; 3]; 2],
}

impl Equalizer {
	pub fn new(sample_rate: f32) -> Self {
		Self {
			sample_rate,
			bands: [[Biquad::default(); 3]; 2],
		}
	}

	pub fn apply(&mut self, values: &ParamValues) {
		for channel in &mut self.bands {
			channel[0].set(
				BiquadShape::LowShelf,
				values.get(LOW_FREQUENCY),
				SHELF_Q,
				values.get(LOW_GAIN),
				self.sample_rate,
			);
			channel[1].set(
				BiquadShape::Peak,
				values.get(MID_FREQUENCY),
				values.get(MID_Q),
				values.get(MID_GAIN),
				self.sample_rate,
			);
			channel[2].set(
				BiquadShape::HighShelf,
				values.get(HIGH_FREQUENCY),
				SHELF_Q,
				values.get(HIGH_GAIN),
				self.sample_rate,
			);
		}
	}

	pub fn reset(&mut self) {
		self.bands.iter_mut().flatten().for_each(Biquad::reset);
	}

	pub fn process(&mut self, left: &mut [f32], right: &mut [f32]) {
		for (samples, bands) in [left, right].into_iter().zip(self.bands.iter_mut()) {
			for sample in samples.iter_mut() {
				*sample = bands.iter_mut().fold(*sample, |value, band| band.process(value));
			}
		}
	}
}
