use std::fs;
use std::path::PathBuf;
use std::process;
use std::sync::atomic::{AtomicUsize, Ordering};

use resona::effects::EffectKind;
use resona::sound::wav::{self, WavFormat};
use resona::sound::{AudioClip, WaveformSummary, edit};

const SAMPLE_RATE: u32 = 48_000;

struct TempFile(PathBuf);

impl TempFile {
	fn new(extension: &str) -> Self {
		static COUNTER: AtomicUsize = AtomicUsize::new(0);

		let name = format!(
			"resona-sound-{}-{}.{extension}",
			process::id(),
			COUNTER.fetch_add(1, Ordering::Relaxed)
		);

		Self(std::env::temp_dir().join(name))
	}
}

impl Drop for TempFile {
	fn drop(&mut self) {
		let _ = fs::remove_file(&self.0);
	}
}

fn ramp(frames: usize) -> AudioClip {
	let left: Vec<f32> = (0..frames).map(|index| index as f32 / frames as f32).collect();
	let right = left.iter().map(|sample| -sample).collect();

	AudioClip::from_channels(SAMPLE_RATE, left, right)
}

#[test]
fn interleaved_audio_splits_into_channels() {
	let clip = AudioClip::from_interleaved(SAMPLE_RATE, 2, &[0.1, 0.2, 0.3, 0.4]);

	assert_eq!(clip.left(), &[0.1, 0.3]);
	assert_eq!(clip.right(), &[0.2, 0.4]);
	assert_eq!(clip.interleaved(), vec![0.1, 0.2, 0.3, 0.4]);
}

#[test]
fn mono_audio_is_duplicated() {
	let clip = AudioClip::from_interleaved(SAMPLE_RATE, 1, &[0.5, -0.5]);

	assert_eq!(clip.left(), clip.right());
	assert_eq!(clip.len(), 2);
}

#[test]
fn ranges_are_clamped() {
	let clip = ramp(10);

	assert_eq!(clip.clamp_range(5..100), 5..10);
	assert_eq!(clip.clamp_range(50..100), 10..10);
	assert_eq!(clip.slice(8..20).len(), 2);
}

#[test]
fn crop_and_delete_change_the_length() {
	let clip = ramp(100);

	assert_eq!(edit::crop(&clip, 10..30).len(), 20);

	let mut shorter = clip.clone();
	edit::delete(&mut shorter, 10..30);
	assert_eq!(shorter.len(), 80);
	assert_eq!(shorter.left()[10], clip.left()[30]);
}

#[test]
fn insert_places_audio_at_position() {
	let mut clip = ramp(10);
	let other = AudioClip::silence(SAMPLE_RATE, 5);

	edit::insert(&mut clip, 3, &other);

	assert_eq!(clip.len(), 15);
	assert_eq!(clip.left()[3..8], [0.0; 5]);
}

#[test]
fn normalize_sets_the_peak() {
	let mut clip = AudioClip::from_channels(SAMPLE_RATE, vec![0.1, -0.25], vec![0.05, 0.2]);

	edit::normalize(&mut clip, 0..2, 0.0);

	assert!((clip.peak(0..2) - 1.0).abs() < 1e-6);
}

#[test]
fn reverse_and_invert_transform_samples() {
	let mut clip = ramp(4);
	let original = clip.clone();

	edit::reverse(&mut clip, 0..4);
	assert_eq!(clip.left()[0], original.left()[3]);

	edit::invert(&mut clip, 0..4);
	assert_eq!(clip.left()[0], -original.left()[3]);
}

#[test]
fn fades_start_and_end_at_silence() {
	let mut clip = AudioClip::from_channels(SAMPLE_RATE, vec![1.0; 100], vec![1.0; 100]);

	edit::fade_in(&mut clip, 0..50);
	edit::fade_out(&mut clip, 50..100);

	assert_eq!(clip.left()[0], 0.0);
	assert!(clip.left()[49] > 0.9);
	assert!(clip.left()[99] < 0.05);
}

#[test]
fn silence_and_gain_affect_only_the_range() {
	let mut clip = AudioClip::from_channels(SAMPLE_RATE, vec![0.5; 10], vec![0.5; 10]);

	edit::silence(&mut clip, 0..5);
	edit::gain(&mut clip, 5..10, -6.0206);

	assert_eq!(clip.left()[0], 0.0);
	assert!((clip.left()[9] - 0.25).abs() < 1e-3);
}

#[test]
fn offline_effects_process_the_range() {
	let mut clip = AudioClip::from_channels(SAMPLE_RATE, vec![1.0; 4_800], vec![1.0; 4_800]);
	let mut values = EffectKind::Distortion.default_values();
	values.set(2, -20.0);

	edit::apply_effect(&mut clip, 0..2_400, EffectKind::Distortion, &values);

	assert!(clip.left()[100] < 0.2);
	assert_eq!(clip.left()[3_000], 1.0);
}

#[test]
fn waveform_summary_matches_the_samples() {
	let clip = ramp(10_000);
	let summary = WaveformSummary::new(&clip, 256);
	let (low, high) = summary.range(&clip, 0..10_000);

	assert!(low <= -0.99 && high >= 0.99);

	let (low, high) = summary.range(&clip, 0..10);
	assert!(high < 0.01 && low > -0.01);
	assert_eq!(summary.range(&clip, 20_000..30_000), (0.0, 0.0));
}

#[test]
fn wav_round_trips_in_every_format() {
	let clip = AudioClip::from_channels(
		SAMPLE_RATE,
		vec![0.0, 0.5, -0.5, 0.25],
		vec![0.1, -0.1, 0.9, -0.9],
	);

	for format in WavFormat::ALL {
		let file = TempFile::new("wav");
		wav::write(&file.0, &clip, format).unwrap();

		let loaded = wav::read(&file.0).unwrap();
		let tolerance = if format == WavFormat::Pcm16 { 1e-4 } else { 1e-6 };

		assert_eq!(loaded.sample_rate(), SAMPLE_RATE);
		assert_eq!(loaded.len(), clip.len());

		for (loaded, original) in loaded.interleaved().iter().zip(clip.interleaved()) {
			assert!((loaded - original).abs() < tolerance, "{format:?}");
		}
	}
}

#[test]
fn reading_a_missing_wav_fails() {
	assert!(wav::read(&TempFile::new("wav").0).is_err());
}

#[test]
fn deleting_everything_leaves_an_empty_sound() {
	let mut clip = AudioClip::from_channels(SAMPLE_RATE, vec![0.5; 480], vec![-0.5; 480]);
	let everything = 0..clip.len();

	edit::delete(&mut clip, everything);

	assert!(clip.is_empty());
	assert_eq!(clip.sample_rate(), SAMPLE_RATE);
}
