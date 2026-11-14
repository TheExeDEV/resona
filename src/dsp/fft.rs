use std::f32::consts::TAU;

pub fn fft(real: &mut [f32], imaginary: &mut [f32]) {
	let length = real.len().min(imaginary.len());

	if length < 2 || !length.is_power_of_two() {
		return;
	}

	let bits = length.trailing_zeros();

	for index in 0..length {
		let reversed = index.reverse_bits() >> (usize::BITS - bits);

		if reversed > index {
			real.swap(index, reversed);
			imaginary.swap(index, reversed);
		}
	}

	let mut size = 2;

	while size <= length {
		let half = size / 2;
		let step = -TAU / size as f32;

		for start in (0..length).step_by(size) {
			for offset in 0..half {
				let (sin, cos) = (step * offset as f32).sin_cos();
				let even = start + offset;
				let odd = even + half;
				let odd_real = real[odd] * cos - imaginary[odd] * sin;
				let odd_imaginary = real[odd] * sin + imaginary[odd] * cos;

				real[odd] = real[even] - odd_real;
				imaginary[odd] = imaginary[even] - odd_imaginary;
				real[even] += odd_real;
				imaginary[even] += odd_imaginary;
			}
		}

		size *= 2;
	}
}

pub fn hann_window(length: usize) -> Vec<f32> {
	let span = length.saturating_sub(1).max(1) as f32;

	(0..length)
		.map(|index| 0.5 - 0.5 * (TAU * index as f32 / span).cos())
		.collect()
}
