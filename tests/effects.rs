use resona::effects::{EffectKind, EffectUnit, MAX_PARAMS, ParamValues};

const SAMPLE_RATE: f32 = 48_000.0;
const FRAMES: usize = 9_600;

fn sine(frequency: f32, amplitude: f32) -> Vec<f32> {
	(0..FRAMES)
		.map(|index| (index as f32 * frequency * std::f32::consts::TAU / SAMPLE_RATE).sin() * amplitude)
		.collect()
}

fn rms(samples: &[f32]) -> f32 {
	(samples.iter().map(|sample| sample * sample).sum::<f32>() / samples.len().max(1) as f32).sqrt()
}

fn process(kind: EffectKind, values: &ParamValues, input: &[f32]) -> (Vec<f32>, Vec<f32>) {
	let mut unit = EffectUnit::new(kind, values, SAMPLE_RATE);
	let mut left = input.to_vec();
	let mut right = input.to_vec();

	for (left_block, right_block) in left.chunks_mut(256).zip(right.chunks_mut(256)) {
		unit.process(left_block, right_block);
	}

	(left, right)
}

fn values(kind: EffectKind, changes: &[(usize, f32)]) -> ParamValues {
	let mut values = kind.default_values();

	for &(index, value) in changes {
		values.set(index, value);
	}

	values
}

#[test]
fn every_effect_has_valid_parameters() {
	for kind in EffectKind::ALL {
		let params = kind.params();

		assert!(!params.is_empty(), "{kind:?}");
		assert!(params.len() <= MAX_PARAMS, "{kind:?}");

		for spec in params {
			assert!(
				spec.min <= spec.default && spec.default <= spec.max,
				"{kind:?} {}",
				spec.name
			);
			assert!(!spec.logarithmic || spec.min > 0.0, "{kind:?} {}", spec.name);
		}
	}
}

#[test]
fn every_effect_stays_finite_and_silent_on_silence() {
	for kind in EffectKind::ALL {
		let (left, right) = process(kind, &kind.default_values(), &vec![0.0; FRAMES]);

		assert!(
			left.iter()
				.chain(&right)
				.all(|sample| sample.is_finite() && sample.abs() < 1e-6),
			"{kind:?}"
		);
	}
}

#[test]
fn every_effect_stays_finite_on_loud_input() {
	let input = sine(440.0, 1.0);

	for kind in EffectKind::ALL {
		let (left, right) = process(kind, &kind.default_values(), &input);

		assert!(
			left.iter().chain(&right).all(|sample| sample.is_finite()),
			"{kind:?}"
		);
	}
}

#[test]
fn low_pass_filter_removes_high_frequencies() {
	let lowpass = values(EffectKind::Filter, &[(0, 0.0), (1, 500.0)]);
	let (high, _) = process(EffectKind::Filter, &lowpass, &sine(8_000.0, 1.0));
	let (low, _) = process(EffectKind::Filter, &lowpass, &sine(100.0, 1.0));

	assert!(rms(&high[FRAMES / 2..]) < 0.02);
	assert!(rms(&low[FRAMES / 2..]) > 0.6);
}

#[test]
fn high_pass_filter_removes_low_frequencies() {
	let highpass = values(EffectKind::Filter, &[(0, 1.0), (1, 4_000.0)]);
	let (low, _) = process(EffectKind::Filter, &highpass, &sine(100.0, 1.0));

	assert!(rms(&low[FRAMES / 2..]) < 0.02);
}

#[test]
fn equalizer_boosts_and_cuts() {
	let boost = values(EffectKind::Equalizer, &[(2, 12.0), (3, 1_000.0)]);
	let cut = values(EffectKind::Equalizer, &[(2, -12.0), (3, 1_000.0)]);
	let input = sine(1_000.0, 0.1);
	let (boosted, _) = process(EffectKind::Equalizer, &boost, &input);
	let (cuts, _) = process(EffectKind::Equalizer, &cut, &input);
	let reference = rms(&input[FRAMES / 2..]);

	assert!(rms(&boosted[FRAMES / 2..]) > reference * 3.0);
	assert!(rms(&cuts[FRAMES / 2..]) < reference * 0.4);
}

#[test]
fn flat_equalizer_is_transparent() {
	let input = sine(440.0, 0.5);
	let (output, _) = process(
		EffectKind::Equalizer,
		&EffectKind::Equalizer.default_values(),
		&input,
	);

	assert!((rms(&output[FRAMES / 2..]) - rms(&input[FRAMES / 2..])).abs() < 0.01);
}

#[test]
fn compressor_reduces_loud_signals() {
	let settings = values(EffectKind::Compressor, &[(0, -30.0), (1, 10.0), (2, 1.0)]);
	let input = sine(200.0, 1.0);
	let (output, _) = process(EffectKind::Compressor, &settings, &input);

	assert!(rms(&output[FRAMES / 2..]) < rms(&input[FRAMES / 2..]) * 0.3);
}

#[test]
fn distortion_is_bounded_by_output_level() {
	let settings = values(EffectKind::Distortion, &[(0, 36.0), (2, -6.0)]);
	let (output, _) = process(EffectKind::Distortion, &settings, &sine(200.0, 1.0));

	assert!(output.iter().all(|sample| sample.abs() <= 0.51));
}

#[test]
fn delay_repeats_after_its_time() {
	let settings = values(EffectKind::Delay, &[(0, 10.0), (1, 0.0), (2, 1.0)]);
	let mut input = vec![0.0; FRAMES];
	input[0] = 1.0;
	let (output, _) = process(EffectKind::Delay, &settings, &input);
	let delay_frames = (0.010 * SAMPLE_RATE) as usize;
	let loudest = output
		.iter()
		.enumerate()
		.max_by(|(_, left), (_, right)| left.abs().total_cmp(&right.abs()))
		.map(|(index, _)| index)
		.unwrap();

	assert!(loudest.abs_diff(delay_frames) <= 1, "echo at {loudest}");
}

#[test]
fn reverb_adds_a_tail() {
	let mut input = vec![0.0; FRAMES];
	input[0] = 1.0;
	let (output, _) = process(EffectKind::Reverb, &EffectKind::Reverb.default_values(), &input);

	assert!(rms(&output[FRAMES / 4..]) > 0.0);
}

#[test]
fn parameter_values_are_clamped() {
	let specs = EffectKind::Filter.params();
	let mut values = EffectKind::Filter.default_values();
	values.set(0, 7.3);
	values.set(1, -5.0);
	values.set(3, f32::NAN);

	let values = values.sanitized(specs);

	assert_eq!(values.get(0), 3.0);
	assert_eq!(values.get(1), specs[1].min);
	assert_eq!(values.get(3), specs[3].default);
}

#[test]
fn flat_equalizers_have_a_flat_response() {
	let frequencies = [50.0, 500.0, 5_000.0];

	for kind in [EffectKind::Equalizer, EffectKind::ParametricEq] {
		let curve = kind
			.response_curve(&kind.default_values(), &frequencies, SAMPLE_RATE)
			.unwrap();

		for gain in curve {
			assert!(gain.abs() < 0.5, "{kind:?} {gain}");
		}
	}
}

#[test]
fn parametric_eq_curve_matches_its_processing() {
	let kind = EffectKind::ParametricEq;
	let mut values = kind.default_values();
	values.set(3, 1_000.0);
	values.set(4, 9.0);

	let curve = kind
		.response_curve(&values, &[1_000.0, 100.0], SAMPLE_RATE)
		.unwrap();
	let (processed, _) = process(kind, &values, &sine(1_000.0, 0.1));
	let measured = 20.0 * (rms(&processed[FRAMES / 2..]) / rms(&sine(1_000.0, 0.1)[FRAMES / 2..])).log10();

	assert!((curve[0] - 9.0).abs() < 0.5);
	assert!(curve[1].abs() < 1.0);
	assert!((measured - curve[0]).abs() < 0.5);
}

#[test]
fn only_equalizers_have_bands() {
	for kind in EffectKind::ALL {
		let has_bands = !kind.bands().is_empty();

		assert_eq!(
			has_bands,
			matches!(kind, EffectKind::Equalizer | EffectKind::ParametricEq)
		);
		assert_eq!(
			kind.response_curve(&kind.default_values(), &[100.0], SAMPLE_RATE)
				.is_some(),
			has_bands
		);
	}
}
