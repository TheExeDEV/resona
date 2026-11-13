use std::f32::consts::TAU;

const MAX_FREQUENCY_RATIO: f32 = 0.49;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BiquadShape {
	LowShelf,
	HighShelf,
	Peak,
	LowPass,
	HighPass,
}

#[derive(Clone, Copy, Debug)]
pub struct Biquad {
	b0: f32,
	b1: f32,
	b2: f32,
	a1: f32,
	a2: f32,
	z1: f32,
	z2: f32,
}

impl Default for Biquad {
	fn default() -> Self {
		Self {
			b0: 1.0,
			b1: 0.0,
			b2: 0.0,
			a1: 0.0,
			a2: 0.0,
			z1: 0.0,
			z2: 0.0,
		}
	}
}

impl Biquad {
	pub fn set(&mut self, shape: BiquadShape, frequency_hz: f32, q: f32, gain_db: f32, sample_rate: f32) {
		let frequency = frequency_hz.clamp(1.0, sample_rate * MAX_FREQUENCY_RATIO);
		let omega = TAU * frequency / sample_rate;
		let (sin, cos) = omega.sin_cos();
		let alpha = sin / (2.0 * q.max(0.01));
		let amplitude = 10f32.powf(gain_db / 40.0);
		let shelf = 2.0 * amplitude.sqrt() * alpha;

		let (b0, b1, b2, a0, a1, a2) = match shape {
			BiquadShape::Peak => (
				1.0 + alpha * amplitude,
				-2.0 * cos,
				1.0 - alpha * amplitude,
				1.0 + alpha / amplitude,
				-2.0 * cos,
				1.0 - alpha / amplitude,
			),
			BiquadShape::LowShelf => (
				amplitude * ((amplitude + 1.0) - (amplitude - 1.0) * cos + shelf),
				2.0 * amplitude * ((amplitude - 1.0) - (amplitude + 1.0) * cos),
				amplitude * ((amplitude + 1.0) - (amplitude - 1.0) * cos - shelf),
				(amplitude + 1.0) + (amplitude - 1.0) * cos + shelf,
				-2.0 * ((amplitude - 1.0) + (amplitude + 1.0) * cos),
				(amplitude + 1.0) + (amplitude - 1.0) * cos - shelf,
			),
			BiquadShape::HighShelf => (
				amplitude * ((amplitude + 1.0) + (amplitude - 1.0) * cos + shelf),
				-2.0 * amplitude * ((amplitude - 1.0) + (amplitude + 1.0) * cos),
				amplitude * ((amplitude + 1.0) + (amplitude - 1.0) * cos - shelf),
				(amplitude + 1.0) - (amplitude - 1.0) * cos + shelf,
				2.0 * ((amplitude - 1.0) - (amplitude + 1.0) * cos),
				(amplitude + 1.0) - (amplitude - 1.0) * cos - shelf,
			),
			BiquadShape::LowPass => (
				(1.0 - cos) / 2.0,
				1.0 - cos,
				(1.0 - cos) / 2.0,
				1.0 + alpha,
				-2.0 * cos,
				1.0 - alpha,
			),
			BiquadShape::HighPass => (
				(1.0 + cos) / 2.0,
				-(1.0 + cos),
				(1.0 + cos) / 2.0,
				1.0 + alpha,
				-2.0 * cos,
				1.0 - alpha,
			),
		};

		self.b0 = b0 / a0;
		self.b1 = b1 / a0;
		self.b2 = b2 / a0;
		self.a1 = a1 / a0;
		self.a2 = a2 / a0;
	}

	pub fn copy_coefficients(&mut self, other: &Self) {
		self.b0 = other.b0;
		self.b1 = other.b1;
		self.b2 = other.b2;
		self.a1 = other.a1;
		self.a2 = other.a2;
	}

	pub fn response_db(&self, frequency_hz: f32, sample_rate: f32) -> f32 {
		let omega = TAU * frequency_hz / sample_rate;
		let (sin1, cos1) = omega.sin_cos();
		let (sin2, cos2) = (2.0 * omega).sin_cos();
		let numerator_real = self.b0 + self.b1 * cos1 + self.b2 * cos2;
		let numerator_imaginary = self.b1 * sin1 + self.b2 * sin2;
		let denominator_real = 1.0 + self.a1 * cos1 + self.a2 * cos2;
		let denominator_imaginary = self.a1 * sin1 + self.a2 * sin2;
		let numerator = numerator_real * numerator_real + numerator_imaginary * numerator_imaginary;
		let denominator = (denominator_real * denominator_real
			+ denominator_imaginary * denominator_imaginary)
			.max(f32::MIN_POSITIVE);

		10.0 * (numerator / denominator).max(f32::MIN_POSITIVE).log10()
	}

	pub fn reset(&mut self) {
		self.z1 = 0.0;
		self.z2 = 0.0;
	}

	#[inline]
	pub fn process(&mut self, input: f32) -> f32 {
		let output = self.b0 * input + self.z1;

		self.z1 = self.b1 * input - self.a1 * output + self.z2;
		self.z2 = self.b2 * input - self.a2 * output;

		output
	}
}
