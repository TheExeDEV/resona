use std::fs;
use std::path::PathBuf;
use std::process;

use resona::effects::EffectKind;
use resona::plugins::{
	PluginError, PluginFormat, PluginInstance, PluginReference, default_folders, scan_folders,
};
use resona::project::EffectState;

const SAMPLE_RATE: f32 = 48_000.0;

fn temp_folder(name: &str) -> PathBuf {
	let folder = std::env::temp_dir().join(format!("resona-plugins-{}-{name}", process::id()));
	let _ = fs::remove_dir_all(&folder);
	fs::create_dir_all(&folder).unwrap();

	folder
}

fn reference(format: PluginFormat, path: PathBuf) -> PluginReference {
	PluginReference {
		format,
		path,
		id: "com.example.gain".to_owned(),
		name: "Gain".to_owned(),
	}
}

#[test]
fn every_format_has_default_folders() {
	for format in PluginFormat::ALL {
		assert!(!default_folders(format).is_empty(), "{format:?}");
	}
}

#[test]
fn broken_clap_files_are_reported_not_listed() {
	let folder = temp_folder("broken");
	fs::write(folder.join("Broken.clap"), b"not a library").unwrap();
	fs::write(folder.join("notes.txt"), b"ignored").unwrap();

	let (plugins, problems) = scan_folders(PluginFormat::Clap, std::slice::from_ref(&folder));

	assert!(plugins.is_empty());
	assert_eq!(problems.len(), 1);

	let _ = fs::remove_dir_all(folder);
}

#[test]
fn vst3_bundles_are_listed_by_name() {
	let folder = temp_folder("vst3");
	fs::create_dir_all(folder.join("Space Echo.vst3").join("Contents")).unwrap();

	let (plugins, problems) = scan_folders(PluginFormat::Vst3, std::slice::from_ref(&folder));

	assert!(problems.is_empty());
	assert_eq!(plugins.len(), 1);
	assert_eq!(plugins[0].reference.name, "Space Echo");

	let _ = fs::remove_dir_all(folder);
}

#[test]
fn missing_folders_are_skipped() {
	let (plugins, problems) =
		scan_folders(PluginFormat::Clap, &[PathBuf::from("this/folder/does/not/exist")]);

	assert!(plugins.is_empty());
	assert!(problems.is_empty());
}

#[test]
fn vst3_cannot_be_loaded_yet() {
	let error = PluginInstance::load(
		&reference(PluginFormat::Vst3, PathBuf::from("Gain.vst3")),
		SAMPLE_RATE,
	)
	.unwrap_err();

	assert_eq!(error, PluginError::Unsupported("VST3"));
}

#[test]
fn a_missing_clap_file_fails_to_load() {
	let path = PathBuf::from("this/plugin/does/not/exist.clap");
	let error = PluginInstance::load(&reference(PluginFormat::Clap, path), SAMPLE_RATE).unwrap_err();

	assert!(matches!(error, PluginError::Load(..)));
}

#[cfg(windows)]
#[test]
fn a_library_without_a_clap_entry_is_rejected() {
	let system = std::env::var_os("SystemRoot").map_or_else(|| PathBuf::from(r"C:\Windows"), PathBuf::from);
	let path = system.join("System32").join("version.dll");
	let error = PluginInstance::load(&reference(PluginFormat::Clap, path), SAMPLE_RATE).unwrap_err();

	assert!(matches!(error, PluginError::NotClap(_)));
}

#[test]
fn plugin_effects_survive_a_round_trip() {
	let effect = EffectState::from_plugin(reference(PluginFormat::Clap, PathBuf::from("Gain.clap")));
	let text = serde_json::to_string(&effect).unwrap();
	let loaded: EffectState = serde_json::from_str(&text).unwrap();

	assert_eq!(loaded, effect);
	assert_eq!(loaded.kind, EffectKind::Plugin);
	assert_eq!(loaded.label(), "Gain");
}

#[test]
fn a_plugin_that_cannot_load_passes_audio_through() {
	let effect = EffectState::from_plugin(reference(PluginFormat::Clap, PathBuf::from("missing/Gain.clap")));
	let mut unit = effect.build(SAMPLE_RATE);
	let mut left = vec![0.5; 64];
	let mut right = vec![-0.25; 64];

	unit.process(&mut left, &mut right);

	assert!(effect.loaded_plugin().is_none());
	assert!(left.iter().all(|sample| *sample == 0.5));
	assert!(right.iter().all(|sample| *sample == -0.25));
}

#[test]
fn builtin_effects_keep_their_labels() {
	let effect = EffectState::new(EffectKind::Reverb);

	assert_eq!(effect.label(), "Reverb");
	assert!(effect.plugin.is_none());
}

#[test]
#[ignore = "needs a CLAP plugin: set RESONA_TEST_CLAP to a folder with .clap files"]
fn a_real_clap_effect_processes_audio() {
	const FRAMES: usize = 512;
	const BLOCKS: usize = 64;
	const FREQUENCY: f32 = 440.0;

	let folder = PathBuf::from(std::env::var_os("RESONA_TEST_CLAP").expect("RESONA_TEST_CLAP is not set"));
	let (plugins, problems) = scan_folders(PluginFormat::Clap, &[folder]);

	assert!(problems.is_empty(), "{problems:?}");

	let effect = plugins
		.iter()
		.find(|plugin| plugin.role == resona::plugins::PluginRole::Effect)
		.expect("no CLAP effect in the folder");
	let instance = PluginInstance::load(&effect.reference, SAMPLE_RATE).unwrap();
	let mut processor = instance.processor();
	let mut energy = 0.0_f32;

	for block in 0..BLOCKS {
		let mut left: Vec<f32> = (0..FRAMES)
			.map(|frame| {
				let time = (block * FRAMES + frame) as f32 / SAMPLE_RATE;

				(time * FREQUENCY * std::f32::consts::TAU).sin() * 0.5
			})
			.collect();
		let mut right = left.clone();

		processor.process(&mut left, &mut right);

		assert!(left.iter().chain(&right).all(|sample| sample.is_finite()));
		energy += left.iter().map(|sample| sample * sample).sum::<f32>();
	}

	processor.retire();

	println!(
		"{} by {}: output energy {energy}",
		effect.reference.name, effect.vendor
	);
	assert!(energy > 0.0);
}
