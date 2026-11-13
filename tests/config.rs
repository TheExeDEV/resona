use std::fs;
use std::path::PathBuf;
use std::process;
use std::sync::atomic::{AtomicUsize, Ordering};

use resona::config::{Rgb, Settings};
use resona::dsp::Waveform;
use resona::engine::TEMPO_RANGE;

struct TempDir(PathBuf);

impl TempDir {
	fn new() -> Self {
		static COUNTER: AtomicUsize = AtomicUsize::new(0);

		let name = format!(
			"resona-test-{}-{}",
			process::id(),
			COUNTER.fetch_add(1, Ordering::Relaxed)
		);
		let path = std::env::temp_dir().join(name);
		fs::create_dir_all(&path).unwrap();

		Self(path)
	}

	fn file(&self, name: &str) -> PathBuf {
		self.0.join(name)
	}
}

impl Drop for TempDir {
	fn drop(&mut self) {
		let _ = fs::remove_dir_all(&self.0);
	}
}

#[test]
fn defaults_survive_a_round_trip() {
	let settings = Settings::default();
	let text = toml::to_string_pretty(&settings).unwrap();

	assert_eq!(toml::from_str::<Settings>(&text).unwrap(), settings);
}

#[test]
fn partial_file_falls_back_to_defaults() {
	let settings: Settings = toml::from_str(
		r#"
		[engine]
		tempo_bpm = 90.0

		[synth]
		waveform = "square"
		"#,
	)
	.unwrap();

	assert_eq!(settings.engine.tempo_bpm, 90.0);
	assert_eq!(settings.synth.waveform, Waveform::Square);
	assert_eq!(settings.ui, Settings::default().ui);
	assert_eq!(
		settings.engine.beats_per_bar,
		Settings::default().engine.beats_per_bar
	);
}

#[test]
fn sanitize_clamps_out_of_range_values() {
	let mut settings = Settings::default();
	settings.engine.tempo_bpm = f32::NAN;
	settings.engine.max_block_frames = 0;
	settings.synth.max_voices = 10_000;
	settings.synth.default_velocity = 3.0;
	settings.ui.refresh_rate_hz = 0;

	let settings = settings.sanitized();

	assert_eq!(settings.engine.tempo_bpm, Settings::default().engine.tempo_bpm);
	assert!(settings.engine.max_block_frames >= 16);
	assert_eq!(settings.synth.max_voices, 128);
	assert_eq!(settings.synth.default_velocity, 1.0);
	assert!(settings.ui.refresh_rate_hz >= 10);
	assert!(TEMPO_RANGE.contains(&settings.engine.tempo_bpm));
}

#[test]
fn first_run_writes_default_file() {
	let directory = TempDir::new();
	let path = directory.file("nested/settings.toml");

	let settings = Settings::load_or_create(&path);

	assert_eq!(settings, Settings::default());
	assert!(path.exists());
	assert_eq!(Settings::load(&path).unwrap(), settings);
}

#[test]
fn broken_file_is_kept_and_defaults_are_used() {
	let directory = TempDir::new();
	let path = directory.file("settings.toml");
	fs::write(&path, "this is = = not toml").unwrap();

	assert_eq!(Settings::load_or_create(&path), Settings::default());
	assert_eq!(fs::read_to_string(&path).unwrap(), "this is = = not toml");
}

#[test]
fn saved_changes_are_loaded_back() {
	let directory = TempDir::new();
	let path = directory.file("settings.toml");

	let mut settings = Settings::default();
	settings.engine.tempo_bpm = 174.0;
	settings.audio.output_device = Some("Speakers".to_owned());
	settings.theme.accent = Rgb::new(1, 2, 3);
	settings.save(&path).unwrap();

	assert_eq!(Settings::load(&path).unwrap(), settings);
}

#[test]
fn colors_parse_and_print_as_hex() {
	assert_eq!("#FF9F1C".parse::<Rgb>().unwrap(), Rgb::new(0xFF, 0x9F, 0x1C));
	assert_eq!(" #00ff7f ".parse::<Rgb>().unwrap(), Rgb::new(0x00, 0xFF, 0x7F));
	assert_eq!(Rgb::new(10, 11, 12).to_string(), "#0A0B0C");

	for invalid in ["", "FF9F1C", "#FFF", "#GG0000", "#FF9F1C00", "#ÿÿÿ"] {
		assert!(invalid.parse::<Rgb>().is_err(), "{invalid}");
	}
}
