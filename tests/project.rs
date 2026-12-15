use std::fs;
use std::path::PathBuf;
use std::process;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use resona::app::export::render_project;
use resona::config::Settings;
use resona::effects::EffectKind;
use resona::engine::{EngineCommand, MAX_INSERTS, MixerTarget, Note};
use resona::instruments::InstrumentKind;
use resona::project::song::{compile, steps_for_seconds};
use resona::project::{
	ClipSource, Pattern, PlayMode, Playlist, PlaylistClip, Project, ProjectSetup, project_file_in,
};
use resona::sound::AudioClip;

const SAMPLE_RATE: f32 = 48_000.0;
const MAX_CHANNELS: usize = 8;

struct TempDir(PathBuf);

impl TempDir {
	fn new() -> Self {
		static COUNTER: AtomicUsize = AtomicUsize::new(0);

		let name = format!(
			"resona-project-{}-{}",
			process::id(),
			COUNTER.fetch_add(1, Ordering::Relaxed)
		);
		let path = std::env::temp_dir().join(name);
		fs::create_dir_all(&path).unwrap();

		Self(path)
	}
}

impl Drop for TempDir {
	fn drop(&mut self) {
		let _ = fs::remove_dir_all(&self.0);
	}
}

fn setup() -> ProjectSetup {
	ProjectSetup::from_settings(&Settings::default(), MAX_CHANNELS, SAMPLE_RATE)
}

fn project() -> (Project, Vec<EngineCommand>) {
	let mut commands = Vec::new();
	let project = Project::from_settings(&Settings::default(), MAX_CHANNELS, SAMPLE_RATE, &mut commands);

	(project, commands)
}

fn empty_project() -> (Project, Vec<EngineCommand>) {
	let mut commands = Vec::new();
	let mut project = Project::new(setup());
	project.reset(&[], &mut commands);

	(project, commands)
}

fn note(start: u32, length: u32, key: u8) -> Note {
	Note {
		start,
		length,
		key,
		velocity: 0.8,
	}
}

#[test]
fn default_project_has_the_configured_channels() {
	let (project, commands) = project();
	let kinds: Vec<InstrumentKind> = project.channels().iter().map(|channel| channel.kind).collect();

	assert_eq!(kinds, Settings::default().project.default_channels);
	assert_eq!(project.selected(), Some(0));
	assert_eq!(project.patterns().len(), 1);
	assert_eq!(
		project.playlist().tracks.len(),
		Settings::default().project.playlist_tracks
	);
	assert!(!project.is_dirty());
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
	assert!(project.is_dirty());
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
fn steps_toggle_on_and_off_in_the_current_pattern() {
	let (mut project, mut commands) = project();
	let slot = project.channel(0).unwrap().slot;

	project.toggle_step(0, 4, &mut commands);
	assert!(project.pattern().has_step(slot, 4));

	project.toggle_step(0, 4, &mut commands);
	assert!(!project.pattern().has_step(slot, 4));
	assert!(matches!(commands.last(), Some(EngineCommand::SetNotes { .. })));
}

#[test]
fn patterns_keep_their_own_notes() {
	let (mut project, mut commands) = project();
	let slot = project.channel(0).unwrap().slot;

	project.toggle_step(0, 0, &mut commands);
	let second = project.add_pattern(&mut commands);
	assert_eq!(project.current_pattern_index(), second);
	assert!(!project.pattern().has_step(slot, 0));

	project.toggle_step(0, 8, &mut commands);
	project.select_pattern(0, &mut commands);

	assert!(project.pattern().has_step(slot, 0));
	assert!(!project.pattern().has_step(slot, 8));
	assert_eq!(project.patterns()[1].notes(slot).len(), 1);
}

#[test]
fn piano_roll_notes_replace_same_position() {
	let (mut project, mut commands) = project();
	let slot = project.channel(0).unwrap().slot;

	project.add_note(0, note(2, 1, 64), &mut commands);
	project.add_note(0, note(2, 4, 64), &mut commands);

	assert_eq!(project.pattern().notes(slot).len(), 1);
	assert_eq!(project.pattern().notes(slot)[0].length, 4);
	assert_eq!(project.pattern().note_at(slot, 5, 64), Some(0));
}

#[test]
fn removing_a_pattern_removes_its_clips_and_reindexes() {
	let (mut project, mut commands) = project();

	project.add_pattern(&mut commands);
	project.add_pattern(&mut commands);
	project.add_clip(0, 0, ClipSource::Pattern(0), &mut commands);
	project.add_clip(1, 0, ClipSource::Pattern(1), &mut commands);
	project.add_clip(2, 0, ClipSource::Pattern(2), &mut commands);

	project.remove_pattern(1, &mut commands);

	let sources: Vec<ClipSource> = project.playlist().clips.iter().map(|clip| clip.source).collect();
	assert_eq!(sources, vec![ClipSource::Pattern(0), ClipSource::Pattern(1)]);
	assert_eq!(project.patterns().len(), 2);
}

#[test]
fn the_last_pattern_cannot_be_removed() {
	let (mut project, mut commands) = project();

	project.remove_pattern(0, &mut commands);

	assert_eq!(project.patterns().len(), 1);
}

#[test]
fn clips_take_the_length_of_their_source() {
	let (mut project, mut commands) = project();
	project.set_pattern_steps(32, &mut commands);

	let clip = project
		.add_clip(0, 16, ClipSource::Pattern(0), &mut commands)
		.unwrap();

	assert_eq!(project.playlist().clips[clip].length, 32);
	assert_eq!(project.playlist().song_steps(), 48);
}

#[test]
fn clips_move_resize_and_delete() {
	let (mut project, mut commands) = project();
	let clip = project
		.add_clip(0, 0, ClipSource::Pattern(0), &mut commands)
		.unwrap();

	project.move_clip(clip, 3, 64, &mut commands);
	project.resize_clip(clip, 8, &mut commands);

	let moved = project.playlist().clips[clip];
	assert_eq!((moved.track, moved.start, moved.length), (3, 64, 8));
	assert_eq!(project.playlist().clip_at(3, 70), Some(clip));
	assert_eq!(project.playlist().clip_at(3, 72), None);

	project.remove_clip(clip, &mut commands);
	assert!(project.playlist().clips.is_empty());
}

#[test]
fn audio_clips_follow_their_sample_length() {
	let (mut project, mut commands) = project();
	let tempo = project.tempo_bpm();
	let seconds = 60.0 / f64::from(tempo) * 2.0;
	let clip = Arc::new(AudioClip::silence(48_000, (seconds * 48_000.0) as usize));
	let index = project.add_sampler("Vocal", clip, &mut commands).unwrap();
	let slot = project.channel(index).unwrap().slot;

	let placed = project
		.add_clip(1, 0, ClipSource::Audio(slot), &mut commands)
		.unwrap();

	assert_eq!(
		project.playlist().clips[placed].length,
		steps_for_seconds(seconds, tempo, 4)
	);
	assert_eq!(project.source_name(ClipSource::Audio(slot)), "Vocal");

	project.remove_channel(index, &mut commands);
	assert!(project.playlist().clips.is_empty());
}

#[test]
fn song_repeats_patterns_across_long_clips() {
	let mut pattern = Pattern::new("Beat", 4, 0);
	pattern.notes_mut(0).push(note(0, 1, 60));
	pattern.notes_mut(0).push(note(2, 4, 62));

	let mut playlist = Playlist::new(2);
	playlist.add(PlaylistClip {
		track: 0,
		start: 8,
		length: 10,
		source: ClipSource::Pattern(0),
	});

	let song = compile(&[pattern], &playlist, &[], 16);
	let starts: Vec<u32> = song.notes(0).iter().map(|note| note.start).collect();

	assert_eq!(starts, vec![8, 10, 12, 14, 16]);
	assert_eq!(song.notes(0)[1].length, 4);
	assert_eq!(song.notes(0)[4].length, 1);
	assert_eq!(song.steps, 18);
}

#[test]
fn muted_tracks_are_left_out_of_the_song() {
	let mut pattern = Pattern::new("Beat", 4, 0);
	pattern.notes_mut(0).push(note(0, 1, 60));

	let mut playlist = Playlist::new(1);
	playlist.add(PlaylistClip {
		track: 0,
		start: 0,
		length: 4,
		source: ClipSource::Pattern(0),
	});
	playlist.tracks[0].muted = true;

	assert!(compile(&[pattern], &playlist, &[], 16).notes(0).is_empty());
}

#[test]
fn song_mode_sends_the_arrangement_to_the_engine() {
	let (mut project, mut commands) = project();

	project.toggle_step(0, 0, &mut commands);
	project.add_clip(0, 32, ClipSource::Pattern(0), &mut commands);
	commands.clear();

	project.set_mode(PlayMode::Song, &mut commands);

	assert!(
		commands
			.iter()
			.any(|command| matches!(command, EngineCommand::SetPatternLength(48)))
	);
	assert!(commands.iter().any(|command| matches!(
		command,
		EngineCommand::SetNotes { notes, .. } if notes.iter().any(|note| note.start == 32)
	)));
	assert_eq!(project.loop_steps(), 48);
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
fn reset_restores_a_clean_project() {
	let (mut project, mut commands) = project();

	project.add_channel(InstrumentKind::Synth, &mut commands);
	project.add_pattern(&mut commands);
	project.add_clip(0, 0, ClipSource::Pattern(0), &mut commands);
	project.add_insert(MixerTarget::Master, EffectKind::Reverb, &mut commands);
	project.reset(&[InstrumentKind::Kick], &mut commands);

	assert_eq!(project.channels().len(), 1);
	assert_eq!(project.patterns().len(), 1);
	assert!(project.playlist().clips.is_empty());
	assert!(project.master_inserts().is_empty());
	assert!(!project.is_dirty());
}

#[test]
fn projects_save_and_load_everything() {
	let directory = TempDir::new();
	let path = project_file_in(&directory.0, "Song");
	let (mut project, mut commands) = project();
	let sample = Arc::new(AudioClip::from_channels(
		48_000,
		vec![0.25; 480],
		vec![-0.25; 480],
	));
	let sampler = project.add_sampler("Vox", sample, &mut commands).unwrap();
	let sampler_slot = project.channel(sampler).unwrap().slot;

	project.set_tempo(98.0, &mut commands);
	project.toggle_step(0, 3, &mut commands);
	project.add_pattern(&mut commands);
	project.add_note(1, note(4, 2, 67), &mut commands);
	project.add_clip(0, 0, ClipSource::Pattern(1), &mut commands);
	project.add_clip(2, 16, ClipSource::Audio(sampler_slot), &mut commands);
	project.add_insert(MixerTarget::Master, EffectKind::Reverb, &mut commands);
	project.set_mode(PlayMode::Song, &mut commands);
	project.save(&path).unwrap();

	assert!(!project.is_dirty());
	assert_eq!(project.name(), "Song");
	assert_eq!(path, directory.0.join("Song.resona"));
	assert!(directory.0.join("samples").join("Song").exists());

	let mut commands = Vec::new();
	let loaded = Project::load(&path, setup(), &mut commands).unwrap();

	assert_eq!(loaded.tempo_bpm(), 98.0);
	assert_eq!(loaded.mode(), PlayMode::Song);
	assert_eq!(loaded.channels().len(), project.channels().len());
	assert_eq!(loaded.patterns(), project.patterns());
	assert_eq!(loaded.playlist(), project.playlist());
	assert_eq!(loaded.master_inserts(), project.master_inserts());
	assert_eq!(
		loaded.channel(sampler).unwrap().sample.as_ref().unwrap().left()[0],
		0.25
	);
	assert!(!loaded.is_dirty());
	assert!(
		commands
			.iter()
			.any(|command| matches!(command, EngineCommand::SetTempo(tempo) if *tempo == 98.0))
	);
}

#[test]
fn loading_a_damaged_project_fails() {
	let directory = TempDir::new();
	let path = directory.0.join("broken.resona");
	fs::write(&path, "{ not json").unwrap();

	assert!(Project::load(&path, setup(), &mut Vec::new()).is_err());
}

#[test]
fn exported_pattern_contains_the_programmed_beat() {
	let (mut project, mut commands) = empty_project();
	let kick = project.add_channel(InstrumentKind::Kick, &mut commands).unwrap();
	project.toggle_step(kick, 0, &mut commands);

	let clip = render_project(&Settings::default(), &project, 1, 0.5);
	let bar_seconds = 60.0 / f64::from(project.tempo_bpm()) * 4.0;

	assert!((clip.duration_seconds() - (bar_seconds + 0.5)).abs() < 0.01);
	assert!(clip.peak(0..2_000) > 0.1);
	assert!(clip.peak(clip.len() - 100..clip.len()) < 0.01);
}

#[test]
fn exported_song_follows_the_playlist() {
	let (mut project, mut commands) = empty_project();
	let kick = project.add_channel(InstrumentKind::Kick, &mut commands).unwrap();
	project.toggle_step(kick, 0, &mut commands);
	project.add_clip(0, 32, ClipSource::Pattern(0), &mut commands);
	project.set_mode(PlayMode::Song, &mut commands);

	let clip = render_project(&Settings::default(), &project, 1, 0.0);
	let bar_frames = (60.0 / f64::from(project.tempo_bpm()) * 4.0 * 48_000.0) as usize;

	assert!((clip.duration_seconds() - 60.0 / f64::from(project.tempo_bpm()) * 12.0).abs() < 0.01);
	assert_eq!(clip.peak(0..bar_frames * 2 - 100), 0.0);
	assert!(clip.peak(bar_frames * 2..bar_frames * 2 + 2_000) > 0.1);
}

#[test]
fn empty_pattern_exports_silence() {
	let (project, _) = empty_project();
	let clip = render_project(&Settings::default(), &project, 2, 0.0);

	assert!(!clip.is_empty());
	assert_eq!(clip.peak(0..clip.len()), 0.0);
}

#[test]
fn copies_do_not_change_where_the_project_lives() {
	let directory = TempDir::new();
	let path = project_file_in(&directory.0, "Song");
	let copy = directory.0.join("temp").join("song-rec.resona");
	let (mut project, mut commands) = project();
	let sample = Arc::new(AudioClip::from_channels(48_000, vec![0.5; 64], vec![0.5; 64]));

	project.add_sampler("Vox", sample, &mut commands).unwrap();
	project.save(&path).unwrap();
	project.set_tempo(140.0, &mut commands);
	project.save_copy(&copy).unwrap();

	assert!(project.is_dirty());
	assert_eq!(project.path(), Some(path.as_path()));
	assert!(directory.0.join("temp").join("samples").join("song-rec").exists());

	let recovered = Project::load(&copy, setup(), &mut Vec::new()).unwrap();

	assert_eq!(recovered.tempo_bpm(), 140.0);
}

#[test]
fn detached_projects_ask_for_a_new_place() {
	let directory = TempDir::new();
	let path = project_file_in(&directory.0, "Song");
	let (mut project, _) = project();

	project.save(&path).unwrap();
	project.detach_from_file();

	assert!(project.path().is_none());
	assert!(project.is_dirty());
}
