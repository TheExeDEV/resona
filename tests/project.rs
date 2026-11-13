use std::sync::Arc;

use resona::app::export::render_pattern;
use resona::config::Settings;
use resona::effects::EffectKind;
use resona::engine::{EngineCommand, MAX_INSERTS, MixerTarget, Note};
use resona::instruments::InstrumentKind;
use resona::project::Project;
use resona::sound::AudioClip;

const SAMPLE_RATE: f32 = 48_000.0;
const MAX_CHANNELS: usize = 8;

fn project() -> (Project, Vec<EngineCommand>) {
	let mut commands = Vec::new();
	let project = Project::from_settings(&Settings::default(), MAX_CHANNELS, SAMPLE_RATE, &mut commands);

	(project, commands)
}

#[test]
fn default_project_has_the_configured_channels() {
	let (project, commands) = project();
	let kinds: Vec<InstrumentKind> = project.channels().iter().map(|channel| channel.kind).collect();

	assert_eq!(kinds, Settings::default().project.default_channels);
	assert_eq!(project.selected(), Some(0));
	assert!(
		commands
			.iter()
			.any(|command| matches!(command, EngineCommand::SetChannel { kind: Some(_), .. }))
	);
}

#[test]
fn channels_get_unique_names_and_free_slots() {
	let (mut project, mut commands) = project();

	let first = project.add_channel(InstrumentKind::Kick, &mut commands).unwrap();
	let second = project.add_channel(InstrumentKind::Kick, &mut commands).unwrap();

	assert_ne!(
		project.channel(first).unwrap().name,
		project.channel(second).unwrap().name
	);
	assert_ne!(
		project.channel(first).unwrap().slot,
		project.channel(second).unwrap().slot
	);
}

#[test]
fn slots_run_out_at_the_limit_and_are_reused() {
	let (mut project, mut commands) = project();

	while project
		.add_channel(InstrumentKind::Synth, &mut commands)
		.is_some()
	{}
	assert_eq!(project.channels().len(), MAX_CHANNELS);

	let freed = project.channel(2).unwrap().slot;
	project.remove_channel(2, &mut commands);
	let index = project.add_channel(InstrumentKind::Clap, &mut commands).unwrap();

	assert_eq!(project.channel(index).unwrap().slot, freed);
}

#[test]
fn removing_a_channel_clears_its_slot() {
	let (mut project, mut commands) = project();
	let slot = project.channel(0).unwrap().slot;
	commands.clear();

	project.remove_channel(0, &mut commands);

	assert!(
		matches!(commands[..], [EngineCommand::SetChannel { slot: cleared, kind: None }] if cleared == slot)
	);
}

#[test]
fn steps_toggle_on_and_off() {
	let (mut project, mut commands) = project();

	project.toggle_step(0, 4, &mut commands);
	assert!(project.channel(0).unwrap().has_step(4));

	project.toggle_step(0, 4, &mut commands);
	assert!(!project.channel(0).unwrap().has_step(4));
	assert!(matches!(commands.last(), Some(EngineCommand::SetNotes { .. })));
}

#[test]
fn piano_roll_notes_replace_same_position() {
	let (mut project, mut commands) = project();
	let note = |length| Note {
		start: 2,
		length,
		key: 64,
		velocity: 0.8,
	};

	project.add_note(0, note(1), &mut commands);
	project.add_note(0, note(4), &mut commands);

	let notes = &project.channel(0).unwrap().notes;
	assert_eq!(notes.len(), 1);
	assert_eq!(notes[0].length, 4);
	assert_eq!(project.channel(0).unwrap().notes_at(5, 64).count(), 1);
}

#[test]
fn insert_chain_is_limited_and_reorderable() {
	let (mut project, mut commands) = project();
	let target = MixerTarget::Master;

	for _ in 0..MAX_INSERTS {
		assert!(project.add_insert(target, EffectKind::Delay, &mut commands));
	}

	assert!(!project.add_insert(target, EffectKind::Reverb, &mut commands));

	project.remove_insert(target, 0, &mut commands);
	project.add_insert(target, EffectKind::Reverb, &mut commands);
	project.move_insert(target, MAX_INSERTS - 1, true, &mut commands);

	assert_eq!(project.inserts(target)[MAX_INSERTS - 2].kind, EffectKind::Reverb);
}

#[test]
fn insert_values_are_clamped() {
	let (mut project, mut commands) = project();
	let target = MixerTarget::Channel(project.channel(0).unwrap().slot);

	project.add_insert(target, EffectKind::Filter, &mut commands);
	project.set_insert_value(target, 0, 1, 1.0e9, &mut commands);

	assert_eq!(
		project.inserts(target)[0].values.get(1),
		EffectKind::Filter.params()[1].max
	);
}

#[test]
fn sampler_channels_carry_their_clip() {
	let (mut project, mut commands) = project();
	let clip = Arc::new(AudioClip::silence(48_000, 100));

	let index = project
		.add_sampler("Vocal", Arc::clone(&clip), &mut commands)
		.unwrap();

	assert_eq!(project.channel(index).unwrap().kind, InstrumentKind::Sampler);
	assert_eq!(project.channel(index).unwrap().name, "Vocal");
	assert!(
		commands
			.iter()
			.any(|command| matches!(command, EngineCommand::SetSample { clip: Some(_), .. }))
	);
}

#[test]
fn reset_restores_the_default_channels() {
	let (mut project, mut commands) = project();

	project.add_channel(InstrumentKind::Synth, &mut commands);
	project.add_insert(MixerTarget::Master, EffectKind::Reverb, &mut commands);
	project.reset(&[InstrumentKind::Kick], &mut commands);

	assert_eq!(project.channels().len(), 1);
	assert!(project.master_inserts().is_empty());
}

#[test]
fn exported_pattern_contains_the_programmed_beat() {
	let settings = Settings::default();
	let mut commands = Vec::new();
	let mut project = Project::new(
		resona::project::ChannelDefaults::from_settings(&settings),
		16,
		4,
		MAX_CHANNELS,
		SAMPLE_RATE,
	);

	let kick = project.add_channel(InstrumentKind::Kick, &mut commands).unwrap();
	project.toggle_step(kick, 0, &mut commands);

	let clip = render_pattern(&settings, &project, 1, 0.5);
	let bar_seconds = 60.0 / f64::from(settings.engine.tempo_bpm) * 4.0;

	assert!((clip.duration_seconds() - (bar_seconds + 0.5)).abs() < 0.01);
	assert!(clip.peak(0..2_000) > 0.1);
	assert!(clip.peak(clip.len() - 100..clip.len()) < 0.01);
}

#[test]
fn empty_pattern_exports_silence() {
	let settings = Settings::default();
	let project = Project::new(
		resona::project::ChannelDefaults::from_settings(&settings),
		16,
		4,
		MAX_CHANNELS,
		SAMPLE_RATE,
	);

	let clip = render_pattern(&settings, &project, 2, 0.0);

	assert!(!clip.is_empty());
	assert_eq!(clip.peak(0..clip.len()), 0.0);
}
