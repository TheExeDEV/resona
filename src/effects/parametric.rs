use super::{EqBand, ParamSpec, ParamValues};
use crate::dsp::units::db_to_gain;
use crate::dsp::{Biquad, BiquadShape};

const LOW_CUT: usize = 0;
const LOW_FREQUENCY: usize = 1;
const LOW_GAIN: usize = 2;
const MID_ONE_FREQUENCY: usize = 3;
const MID_ONE_GAIN: usize = 4;
const MID_ONE_Q: usize = 5;
const MID_TWO_FREQUENCY: usize = 6;
const MID_TWO_GAIN: usize = 7;
const MID_TWO_Q: usize = 8;
const HIGH_FREQUENCY: usize = 9;
const HIGH_GAIN: usize = 10;
const HIGH_CUT: usize = 11;
const OUTPUT: usize = 12;
const BUTTERWORTH_Q: f32 = 0.707;
const BANDS_PER_CHANNEL: usize = 6;

pub(super) const PARAMS: &[ParamSpec] = &[
	ParamSpec::logarithmic("Low cut", 10.0, 2_000.0, 10.0, "Hz"),
	ParamSpec::logarithmic("Low freq", 20.0, 1_000.0, 100.0, "Hz"),
	ParamSpec::linear("Low", -18.0, 18.0, 0.0, "dB"),
	ParamSpec::logarithmic("Mid 1 freq", 40.0, 16_000.0, 500.0, "Hz"),
	ParamSpec::linear("Mid 1", -18.0, 18.0, 0.0, "dB"),
	ParamSpec::logarithmic("Mid 1 Q", 0.2, 12.0, 1.0, ""),
	ParamSpec::logarithmic("Mid 2 freq", 40.0, 16_000.0, 2_500.0, "Hz"),
	ParamSpec::linear("Mid 2", -18.0, 18.0, 0.0, "dB"),
	ParamSpec::logarithmic("Mid 2 Q", 0.2, 12.0, 1.0, ""),
	ParamSpec::logarithmic("High freq", 1_000.0, 20_000.0, 8_000.0, "Hz"),
	ParamSpec::linear("High", -18.0, 18.0, 0.0, "dB"),
	ParamSpec::logarithmic("High cut", 1_000.0, 22_000.0, 22_000.0, "Hz"),
	ParamSpec::linear("Output", -18.0, 18.0, 0.0, "dB"),
];

pub(super) const BANDS: &[EqBand] = &[
	EqBand {
		label: "LC",
		frequency: LOW_CUT,
		gain: None,
		q: None,
	},
	EqBand {
		label: "L",
		frequency: LOW_FREQUENCY,
		gain: Some(LOW_GAIN),
		q: None,
	},
	EqBand {
		label: "1",
		frequency: MID_ONE_FREQUENCY,
		gain: Some(MID_ONE_GAIN),
		q: Some(MID_ONE_Q),
	},
	EqBand {
		label: "2",
		frequency: MID_TWO_FREQUENCY,
		gain: Some(MID_TWO_GAIN),
		q: Some(MID_TWO_Q),
	},
	EqBand {
		label: "H",
		frequency: HIGH_FREQUENCY,
		gain: Some(HIGH_GAIN),
		q: None,
	},
	EqBand {
		label: "HC",
		frequency: HIGH_CUT,
		gain: None,
		q: None,
	},
];

pub(super) fn design(values: &ParamValues, sample_rate: f32) -> [Biquad; BANDS_PER_CHANNEL] {
	let mut bands = [Biquad::default(); BANDS_PER_CHANNEL];
	let nyquist_guard = sample_rate * 0.45;

	bands[0].set(
		BiquadShape::HighPass,
		values.get(LOW_CUT),
		BUTTERWORTH_Q,
		0.0,
		sample_rate,
	);
	bands[1].set(
		BiquadShape::LowShelf,
		values.get(LOW_FREQUENCY),
		BUTTERWORTH_Q,
		values.get(LOW_GAIN),
		sample_rate,
	);
	bands[2].set(
		BiquadShape::Peak,
		values.get(MID_ONE_FREQUENCY),
		values.get(MID_ONE_Q),
		values.get(MID_ONE_GAIN),
		sample_rate,
	);
	bands[3].set(
		BiquadShape::Peak,
		values.get(MID_TWO_FREQUENCY),
		values.get(MID_TWO_Q),
		values.get(MID_TWO_GAIN),
		sample_rate,
	);
	bands[4].set(
		BiquadShape::HighShelf,
		values.get(HIGH_FREQUENCY),
		BUTTERWORTH_Q,
		values.get(HIGH_GAIN),
		sample_rate,
	);
	bands[5].set(
		BiquadShape::LowPass,
		values.get(HIGH_CUT).min(nyquist_guard),
		BUTTERWORTH_Q,
		0.0,
		sample_rate,
	);

	bands
}

pub(super) fn response_curve(values: &ParamValues, frequencies: &[f32], sample_rate: f32) -> Vec<f32> {
	let bands = design(values, sample_rate);
	let output = values.get(OUTPUT);

	frequencies
		.iter()
		.map(|&frequency| {
			bands
				.iter()
				.map(|band| band.response_db(frequency, sample_rate))
				.sum::<f32>()
				+ output
		})
		.collect()
}

#[derive(Clone, Debug)]
pub struct ParametricEq {
	sample_rate: f32,
	output: f32,
	bands: [[Biquad; BANDS_PER_CHANNEL]; 2],
}

impl ParametricEq {
	pub fn new(sample_rate: f32) -> Self {
		Self {
			sample_rate,
			output: 1.0,
			bands: [[Biquad::default(); BANDS_PER_CHANNEL]; 2],
		}
	}

	pub fn apply(&mut self, values: &ParamValues) {
		let designed = design(values, self.sample_rate);

		for channel in &mut self.bands {
			for (band, target) in channel.iter_mut().zip(designed.iter()) {
				band.copy_coefficients(target);
			}
		}

		self.output = db_to_gain(values.get(OUTPUT));
	}

	pub fn reset(&mut self) {
		self.bands.iter_mut().flatten().for_each(Biquad::reset);
	}

	pub fn process(&mut self, left: &mut [f32], right: &mut [f32]) {
		for (samples, bands) in [left, right].into_iter().zip(self.bands.iter_mut()) {
			for sample in samples.iter_mut() {
				*sample = bands.iter_mut().fold(*sample, |value, band| band.process(value)) * self.output;
			}
		}
	}
}
