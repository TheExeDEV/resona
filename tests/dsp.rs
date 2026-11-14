use resona::dsp::units::{
	MIDI_A4, NoteName, SILENCE_DB, db_to_gain, gain_to_db, midi_to_frequency, octave_start_note,
};
use resona::dsp::{Envelope, EnvelopeParams, EnvelopeStage, Oscillator, SmoothedValue, Waveform};

const SAMPLE_RATE: f32 = 48_000.0;
const TOLERANCE: f32 = 1e-3;

#[test]
fn a4_matches_tuning_reference() {
	assert!((midi_to_frequency(MIDI_A4, 440.0) - 440.0).abs() < TOLERANCE);
	assert!((midi_to_frequency(MIDI_A4, 432.0) - 432.0).abs() < TOLERANCE);
}

#[test]
fn octave_doubles_frequency() {
	let low = midi_to_frequency(48, 440.0);
	let high = midi_to_frequency(60, 440.0);

	assert!((high / low - 2.0).abs() < TOLERANCE);
	assert!((high - 261.6256).abs() < 0.01);
}

#[test]
fn decibels_round_trip() {
	for db in [-60.0, -24.0, -6.0, 0.0, 6.0] {
		assert!((gain_to_db(db_to_gain(db)) - db).abs() < TOLERANCE, "{db} dB");
	}

	assert!((db_to_gain(-6.0206) - 0.5).abs() < TOLERANCE);
}

#[test]
fn silence_maps_to_zero_and_floor() {
	assert_eq!(db_to_gain(SILENCE_DB), 0.0);
	assert_eq!(db_to_gain(f32::NEG_INFINITY), 0.0);
	assert_eq!(gain_to_db(0.0), SILENCE_DB);
	assert_eq!(gain_to_db(-1.0), SILENCE_DB);
}

#[test]
fn note_names_follow_scientific_pitch() {
	assert_eq!(NoteName(60).to_string(), "C4");
	assert_eq!(NoteName(69).to_string(), "A4");
	assert_eq!(NoteName(61).to_string(), "C#4");
	assert_eq!(NoteName(0).to_string(), "C-1");
	assert!(NoteName(61).is_black_key());
	assert!(!NoteName(64).is_black_key());
}

#[test]
fn octave_start_notes() {
	assert_eq!(octave_start_note(4), 60);
	assert_eq!(octave_start_note(0), 12);
	assert_eq!(octave_start_note(20), 127);
}

#[test]
fn every_waveform_stays_in_range() {
	for waveform in Waveform::ALL {
		for frequency in [55.0, 440.0, 5_000.0, 18_000.0] {
			let mut oscillator = Oscillator::default();
			oscillator.set_frequency(frequency, SAMPLE_RATE);

			for _ in 0..SAMPLE_RATE as usize / 10 {
				let sample = oscillator.tick(waveform);

				assert!(sample.is_finite());
				assert!(
					sample.abs() <= 1.1,
					"{waveform:?} at {frequency} Hz gave {sample}"
				);
			}
		}
	}
}

#[test]
fn sine_has_expected_frequency() {
	let frequency = 1_000.0;
	let mut oscillator = Oscillator::default();
	oscillator.set_frequency(frequency, SAMPLE_RATE);

	let samples: Vec<f32> = (0..SAMPLE_RATE as usize)
		.map(|_| oscillator.tick(Waveform::Sine))
		.collect();
	let rising_crossings = samples
		.windows(2)
		.filter(|pair| pair[0] < 0.0 && pair[1] >= 0.0)
		.count();

	assert!((rising_crossings as f32 - frequency).abs() <= 1.0);
}

#[test]
fn oscillator_phase_wraps() {
	let mut oscillator = Oscillator::default();
	oscillator.set_frequency(12_345.0, SAMPLE_RATE);

	for _ in 0..10_000 {
		oscillator.tick(Waveform::Saw);
		assert!((0.0..1.0).contains(&oscillator.phase()));
	}
}

fn envelope_params() -> EnvelopeParams {
	EnvelopeParams {
		attack_seconds: 0.01,
		decay_seconds: 0.01,
		sustain_level: 0.5,
		release_seconds: 0.01,
	}
}

fn tick_for(envelope: &mut Envelope, seconds: f32) -> f32 {
	let mut level = envelope.level();

	for _ in 0..(seconds * SAMPLE_RATE) as usize {
		level = envelope.tick();
	}

	level
}

#[test]
fn envelope_walks_through_all_stages() {
	let mut envelope = Envelope::new(&envelope_params(), SAMPLE_RATE);
	assert_eq!(envelope.stage(), EnvelopeStage::Idle);
	assert_eq!(envelope.tick(), 0.0);

	envelope.note_on();
	assert_eq!(envelope.stage(), EnvelopeStage::Attack);

	tick_for(&mut envelope, 0.0101);
	assert_eq!(envelope.stage(), EnvelopeStage::Decay);

	let sustained = tick_for(&mut envelope, 0.05);
	assert_eq!(envelope.stage(), EnvelopeStage::Sustain);
	assert!((sustained - 0.5).abs() < TOLERANCE);

	envelope.note_off();
	assert_eq!(envelope.stage(), EnvelopeStage::Release);

	let released = tick_for(&mut envelope, 0.0101);
	assert_eq!(released, 0.0);
	assert!(!envelope.is_active());
}

#[test]
fn envelope_with_zero_sustain_finishes_by_itself() {
	let params = EnvelopeParams {
		sustain_level: 0.0,
		..envelope_params()
	};
	let mut envelope = Envelope::new(&params, SAMPLE_RATE);

	envelope.note_on();
	tick_for(&mut envelope, 0.05);

	assert!(!envelope.is_active());
}

#[test]
fn envelope_released_during_silent_attack_ends() {
	let mut envelope = Envelope::new(&envelope_params(), SAMPLE_RATE);

	envelope.note_on();
	envelope.note_off();
	envelope.tick();

	assert!(!envelope.is_active());
}

#[test]
fn envelope_params_are_sanitized() {
	let params = EnvelopeParams {
		attack_seconds: f32::NAN,
		decay_seconds: -1.0,
		sustain_level: 4.0,
		release_seconds: 1_000.0,
	}
	.sanitized();

	assert_eq!(params.attack_seconds, EnvelopeParams::default().attack_seconds);
	assert_eq!(params.decay_seconds, 0.0);
	assert_eq!(params.sustain_level, 1.0);
	assert_eq!(params.release_seconds, *EnvelopeParams::TIME_RANGE.end());
}

#[test]
fn smoothed_value_reaches_target_exactly() {
	let ramp = 100;
	let mut value = SmoothedValue::new(0.0, ramp);
	value.set_target(1.0);

	let mut previous = value.current();

	for _ in 0..ramp - 1 {
		let current = value.tick();

		assert!(current > previous);
		assert!(current < 1.0);
		previous = current;
	}

	assert_eq!(value.tick(), 1.0);
	assert!(!value.is_smoothing());
	assert_eq!(value.tick(), 1.0);
}

#[test]
fn smoothed_value_without_ramp_jumps() {
	let mut value = SmoothedValue::new(0.25, 0);
	value.set_target(0.75);

	assert_eq!(value.current(), 0.75);
	assert_eq!(SmoothedValue::ramp_samples_for(10.0, SAMPLE_RATE), 480);
}

#[test]
fn fft_finds_a_sine_at_its_bin() {
	let size = 1024;
	let bin = 37;
	let mut real: Vec<f32> = (0..size)
		.map(|index| (std::f32::consts::TAU * bin as f32 * index as f32 / size as f32).sin())
		.collect();
	let mut imaginary = vec![0.0; size];

	resona::dsp::fft::fft(&mut real, &mut imaginary);

	let magnitudes: Vec<f32> = real
		.iter()
		.zip(&imaginary)
		.take(size / 2)
		.map(|(re, im)| (re * re + im * im).sqrt())
		.collect();
	let loudest = magnitudes
		.iter()
		.enumerate()
		.max_by(|left, right| left.1.total_cmp(right.1))
		.map(|(index, _)| index)
		.unwrap();

	assert_eq!(loudest, bin);
	assert!((magnitudes[bin] - size as f32 / 2.0).abs() < 1.0);
}

#[test]
fn hann_window_is_zero_at_the_edges() {
	let window = resona::dsp::fft::hann_window(64);

	assert!(window[0].abs() < 1e-6);
	assert!(window[63].abs() < 1e-6);
	assert!((window[32] - 1.0).abs() < 0.01);
}
