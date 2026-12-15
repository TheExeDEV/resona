use std::fs;
use std::path::PathBuf;
use std::process;
use std::sync::atomic::{AtomicUsize, Ordering};

use resona::config::{APPEARANCE_REVISION, AppearanceSettings, Rgb, Settings, THEME_REVISION};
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

#[test]
fn appearance_defaults_are_already_sane() {
	let defaults = AppearanceSettings::default();

	assert_eq!(defaults.clone().sanitized(), defaults);
	assert_eq!(defaults.revision, APPEARANCE_REVISION);
}

#[test]
fn appearance_values_are_clamped() {
	let appearance = AppearanceSettings {
		frost: f32::NAN,
		glass_tint: 4.0,
		ambient_fps: 0,
		..AppearanceSettings::default()
	}
	.sanitized();

	assert_eq!(appearance.frost, AppearanceSettings::default().frost);
	assert_eq!(appearance.glass_tint, 1.0);
	assert_eq!(appearance.ambient_fps, 1);
}

#[test]
fn outdated_appearance_falls_back_to_defaults() {
	let appearance = AppearanceSettings {
		revision: 0,
		frost: 3.0,
		..AppearanceSettings::default()
	}
	.sanitized();

	assert_eq!(appearance, AppearanceSettings::default());
}

#[test]
fn themes_from_older_versions_are_replaced() {
	let text = "[theme]
accent = \"#FF9F1C\"
";
	let settings: Settings = toml::from_str(text).unwrap();
	let settings = settings.sanitized();

	assert_eq!(settings.theme.revision, THEME_REVISION);
	assert_ne!(settings.theme.accent, Rgb::new(0xFF, 0x9F, 0x1C));
}

#[test]
fn appearance_survives_a_round_trip() {
	let settings = Settings::default();
	let text = toml::to_string(&settings).unwrap();
	let loaded: Settings = toml::from_str::<Settings>(&text).unwrap().sanitized();

	assert_eq!(loaded.appearance, settings.appearance);
}

#[test]
fn liquid_glass_settings_calm_down_but_keep_the_theme() {
	let defaults = AppearanceSettings::default();
	let appearance = AppearanceSettings {
		revision: 4,
		refraction: 16.0,
		dispersion: 0.22,
		specular: 0.45,
		frost: 40.0,
		idle_light: 0.7,
		..AppearanceSettings::default()
	}
	.sanitized();

	assert_eq!(appearance.revision, APPEARANCE_REVISION);
	assert_eq!(appearance.refraction, 0.0);
	assert_eq!(appearance.dispersion, 0.0);
	assert_eq!(appearance.specular, 0.0);
	assert_eq!(appearance.frost, defaults.frost);
	assert_eq!(appearance.idle_light, 0.7);
}
