mod common;

use std::sync::Arc;

use common::{CHANNELS, SAMPLE_RATE, peak, render, rms};
use resona::config::Settings;
use resona::dsp::Waveform;
use resona::effects::{EffectKind, EffectUnit};
use resona::engine::{
	self, EngineCommand, EngineConfig, MixerTarget, MusicalPosition, Note, PreviewRequest, TICKS_PER_BEAT,
	Transport, frames_per_beat, grid_events,
};
use resona::instruments::InstrumentKind;
use resona::sound::AudioClip;

const SLOT: usize = 0;
const NOTE: u8 = 69;

fn note_on() -> EngineCommand {
	EngineCommand::NoteOn {
		slot: SLOT,
		note: NOTE,
		velocity: 1.0,
	}
}

fn synth_engine() -> (engine::Engine, engine::EngineHandle) {
	let (engine, mut handle) = common::engine();

	handle.send(EngineCommand::SetChannel {
		slot: SLOT,
		kind: Some(InstrumentKind::Synth),
	});

	(engine, handle)
}

#[test]
fn idle_engine_renders_silence() {
	let (mut engine, _handle) = common::engine();

	assert!(render(&mut engine, 1_024).iter().all(|&sample| sample == 0.0));
}

#[test]
fn empty_slots_ignore_notes() {
	let (mut engine, mut handle) = common::engine();

	handle.send(note_on());

	assert_eq!(peak(&render(&mut engine, 1_024)), 0.0);
}

#[test]
fn centered_note_is_equal_in_both_channels() {
	let (mut engine, mut handle) = synth_engine();

	handle.send(note_on());

	let output = render(&mut engine, 4_800);

	assert!(rms(&output) > 0.0);

	for frame in output.as_chunks::<CHANNELS>().0 {
		assert!((frame[0] - frame[1]).abs() < 1e-6);
	}

	assert_eq!(handle.telemetry().active_voices(), 1);
	assert!(handle.telemetry().take_channel_peak(SLOT) > 0.0);
	assert!(handle.telemetry().take_peak() > 0.0);
	assert_eq!(handle.telemetry().take_peak(), 0.0);
}

#[test]
fn pan_moves_the_signal() {
	let (mut engine, mut handle) = synth_engine();

	handle.send(EngineCommand::SetChannelPan {
		slot: SLOT,
		pan: -1.0,
	});
	render(&mut engine, SAMPLE_RATE as usize / 10);
	handle.send(note_on());

	let output = render(&mut engine, 4_800);
	let left: Vec<f32> = output.iter().step_by(2).copied().collect();
	let right: Vec<f32> = output.iter().skip(1).step_by(2).copied().collect();

	assert!(rms(&left) > 0.0);
	assert!(rms(&right) < rms(&left) * 0.01);
}

#[test]
fn mute_and_solo_silence_channels() {
	let (mut engine, mut handle) = synth_engine();

	handle.send(EngineCommand::SetChannel {
		slot: 1,
		kind: Some(InstrumentKind::Synth),
	});
	handle.send(EngineCommand::SetChannelSolo { slot: 1, solo: true });
	handle.send(note_on());
	render(&mut engine, SAMPLE_RATE as usize / 10);

	assert_eq!(peak(&render(&mut engine, 1_024)), 0.0);

	handle.send(EngineCommand::SetChannelSolo { slot: 1, solo: false });
	handle.send(EngineCommand::SetChannelMute {
		slot: SLOT,
		muted: true,
	});
	render(&mut engine, SAMPLE_RATE as usize / 10);

	assert_eq!(peak(&render(&mut engine, 1_024)), 0.0);
}

#[test]
fn note_off_returns_to_silence() {
	let (mut engine, mut handle) = synth_engine();

	handle.send(note_on());
	render(&mut engine, 2_400);
	handle.send(EngineCommand::NoteOff {
		slot: SLOT,
		note: NOTE,
	});
	render(&mut engine, SAMPLE_RATE as usize);

	assert_eq!(handle.telemetry().active_voices(), 0);
	assert!(render(&mut engine, 256).iter().all(|&sample| sample == 0.0));
}

#[test]
fn sequencer_plays_pattern_notes_on_their_steps() {
	let (mut engine, mut handle) = common::engine();
	let pattern_steps = 4;

	handle.send(EngineCommand::SetChannel {
		slot: SLOT,
		kind: Some(InstrumentKind::Kick),
	});
	handle.send(EngineCommand::SetPatternLength(pattern_steps));
	handle.send(EngineCommand::SetNotes {
		slot: SLOT,
		notes: vec![Note {
			start: 2,
			length: 1,
			key: 60,
			velocity: 1.0,
		}]
		.into_boxed_slice(),
	});
	handle.send(EngineCommand::Play);

	let tempo = Settings::default().engine.tempo_bpm;
	let step_frames = frames_per_beat(SAMPLE_RATE as f32, tempo) / 4.0;
	let output = render(&mut engine, (step_frames * 2.0) as usize - 1);

	assert_eq!(peak(&output), 0.0);
	assert!(peak(&render(&mut engine, 4_800)) > 0.0);
	assert_eq!(handle.telemetry().step(), Some(2));
}

#[test]
fn stop_releases_sequenced_notes() {
	let (mut engine, mut handle) = synth_engine();

	handle.send(EngineCommand::SetNotes {
		slot: SLOT,
		notes: vec![Note {
			start: 0,
			length: 16,
			key: NOTE,
			velocity: 1.0,
		}]
		.into_boxed_slice(),
	});
	handle.send(EngineCommand::Play);
	render(&mut engine, 4_800);
	assert!(handle.telemetry().active_voices() > 0);

	handle.send(EngineCommand::Stop);
	render(&mut engine, SAMPLE_RATE as usize);

	assert_eq!(handle.telemetry().active_voices(), 0);
	assert_eq!(handle.telemetry().step(), None);
}

#[test]
fn transport_advances_only_while_playing() {
	let (mut engine, mut handle) = common::engine();

	render(&mut engine, 1_000);
	assert_eq!(handle.telemetry().playhead_frames(), 0);
	assert!(!handle.telemetry().is_playing());

	handle.send(EngineCommand::Play);
	render(&mut engine, 1_000);
	assert_eq!(handle.telemetry().playhead_frames(), 1_000);
	assert!(handle.telemetry().is_playing());

	handle.send(EngineCommand::Pause);
	render(&mut engine, 1_000);
	assert_eq!(handle.telemetry().playhead_frames(), 1_000);

	handle.send(EngineCommand::Stop);
	render(&mut engine, 16);
	assert_eq!(handle.telemetry().playhead_frames(), 0);

	handle.send(EngineCommand::Seek(12_345));
	render(&mut engine, 16);
	assert_eq!(handle.telemetry().playhead_frames(), 12_345);
}

#[test]
fn render_handles_buffers_larger_than_one_block() {
	let config = EngineConfig {
		max_block_frames: 64,
		..common::config()
	};
	let (mut engine, mut handle) = engine::create(config);

	handle.send(EngineCommand::SetChannel {
		slot: SLOT,
		kind: Some(InstrumentKind::Synth),
	});
	handle.send(EngineCommand::Play);
	handle.send(note_on());

	let output = render(&mut engine, 1_000);

	assert_eq!(engine.block_samples(), 64 * CHANNELS);
	assert_eq!(handle.telemetry().playhead_frames(), 1_000);
	assert!(rms(&output[output.len() - 128..]) > 0.0);
}

#[test]
fn master_gain_ramps_to_silence() {
	let (mut engine, mut handle) = synth_engine();

	handle.send(note_on());
	handle.send(EngineCommand::SetMasterGain(0.0));
	render(&mut engine, SAMPLE_RATE as usize / 10);

	assert_eq!(peak(&render(&mut engine, 512)), 0.0);
}

#[test]
fn insert_effects_process_the_channel_and_return_as_garbage() {
	let (mut engine, mut handle) = synth_engine();
	let mut values = EffectKind::Distortion.default_values();
	values.set(0, 0.0);
	values.set(2, -24.0);

	handle.send(EngineCommand::SetInsert {
		target: MixerTarget::Channel(SLOT),
		index: 0,
		unit: Some(Box::new(EffectUnit::new(
			EffectKind::Distortion,
			&values,
			SAMPLE_RATE as f32,
		))),
	});
	handle.send(note_on());
	let quiet = peak(&render(&mut engine, 4_800));

	handle.send(EngineCommand::SetInsert {
		target: MixerTarget::Channel(SLOT),
		index: 0,
		unit: None,
	});
	let loud = peak(&render(&mut engine, 4_800));

	assert!(quiet < loud * 0.1, "quiet {quiet}, loud {loud}");
	assert_eq!(handle.collect_garbage(), 1);
}

#[test]
fn bypassed_inserts_are_skipped() {
	let (mut engine, mut handle) = synth_engine();
	let mut values = EffectKind::Distortion.default_values();
	values.set(0, 0.0);
	values.set(2, -24.0);

	handle.send(EngineCommand::SetInsert {
		target: MixerTarget::Master,
		index: 0,
		unit: Some(Box::new(EffectUnit::new(
			EffectKind::Distortion,
			&values,
			SAMPLE_RATE as f32,
		))),
	});
	handle.send(EngineCommand::SetInsertBypass {
		target: MixerTarget::Master,
		index: 0,
		bypass: true,
	});
	handle.send(note_on());

	assert!(peak(&render(&mut engine, 4_800)) > 0.05);
}

#[test]
fn preview_plays_a_clip_once() {
	let (mut engine, mut handle) = common::engine();
	let clip = Arc::new(AudioClip::from_channels(
		SAMPLE_RATE,
		vec![0.5; 1_000],
		vec![-0.5; 1_000],
	));

	handle.send(EngineCommand::Preview(Some(PreviewRequest {
		clip,
		start: 0,
		end: 1_000,
	})));

	let output = render(&mut engine, 512);
	assert!((output[0] - 0.5).abs() < 1e-6);
	assert!((output[1] + 0.5).abs() < 1e-6);
	assert!(handle.telemetry().preview_frame().is_some());

	render(&mut engine, 1_024);
	assert_eq!(handle.telemetry().preview_frame(), None);
	assert_eq!(peak(&render(&mut engine, 256)), 0.0);
	assert_eq!(handle.collect_garbage(), 1);
}

#[test]
fn sampler_channel_plays_its_clip() {
	let (mut engine, mut handle) = common::engine();
	let clip = Arc::new(AudioClip::from_channels(
		SAMPLE_RATE,
		vec![0.25; 4_000],
		vec![0.25; 4_000],
	));

	handle.send(EngineCommand::SetChannel {
		slot: SLOT,
		kind: Some(InstrumentKind::Sampler),
	});
	handle.send(EngineCommand::SetSample {
		slot: SLOT,
		clip: Some(clip),
	});
	handle.send(EngineCommand::NoteOn {
		slot: SLOT,
		note: 60,
		velocity: 1.0,
	});

	assert!(peak(&render(&mut engine, 1_000)) > 0.2);
}

#[test]
fn metronome_sounds_only_while_playing() {
	let (mut engine, mut handle) = common::engine();

	handle.send(EngineCommand::SetMetronome(true));
	assert_eq!(peak(&render(&mut engine, 4_800)), 0.0);

	handle.send(EngineCommand::Play);
	assert!(peak(&render(&mut engine, 4_800)) > 0.0);
}

#[test]
fn synth_commands_are_applied() {
	let (mut engine, mut handle) = synth_engine();

	handle.send(EngineCommand::SetWaveform {
		slot: SLOT,
		waveform: Waveform::Triangle,
	});
	render(&mut engine, 16);

	assert_eq!(
		engine.channel(SLOT).and_then(|channel| channel.kind()),
		Some(InstrumentKind::Synth)
	);
}

#[test]
fn tempo_is_clamped() {
	let (mut engine, mut handle) = common::engine();

	handle.send(EngineCommand::SetTempo(1.0e9));
	render(&mut engine, 16);
	assert_eq!(engine.transport().tempo_bpm(), *engine::TEMPO_RANGE.end());

	handle.send(EngineCommand::SetTempo(f32::NAN));
	render(&mut engine, 16);
	assert_eq!(engine.transport().tempo_bpm(), *engine::TEMPO_RANGE.start());
}

#[test]
fn full_queue_reports_dropped_commands() {
	let config = EngineConfig {
		command_queue_capacity: 2,
		..common::config()
	};
	let (_engine, mut handle) = engine::create(config);

	assert!(handle.send(EngineCommand::Play));
	assert!(handle.send(EngineCommand::Stop));
	assert!(!handle.send(EngineCommand::Play));
}

#[test]
fn cpu_load_is_reported() {
	let (mut engine, handle) = common::engine();

	render(&mut engine, 4_800);

	assert!(handle.telemetry().take_cpu_load() > 0.0);
}

#[test]
fn grid_events_land_on_every_interval() {
	let events: Vec<(usize, u64)> = grid_events(0, 1_000, 250.0).collect();
	assert_eq!(events, vec![(0, 0), (250, 1), (500, 2), (750, 3)]);

	let events: Vec<(usize, u64)> = grid_events(260, 300, 250.0).collect();
	assert_eq!(events, vec![(240, 2)]);

	assert_eq!(grid_events(1, 248, 250.0).count(), 0);
	assert_eq!(grid_events(0, 100, 0.0).count(), 0);
}

#[test]
fn frames_per_beat_matches_tempo() {
	assert_eq!(frames_per_beat(48_000.0, 120.0), 24_000.0);
	assert_eq!(frames_per_beat(44_100.0, 60.0), 44_100.0);
}

#[test]
fn musical_position_counts_bars_beats_and_ticks() {
	let beat = 24_000.0;

	assert_eq!(
		MusicalPosition::from_frames(0, beat, 4),
		MusicalPosition {
			bar: 1,
			beat: 1,
			tick: 0
		}
	);
	assert_eq!(
		MusicalPosition::from_frames(24_000, beat, 4),
		MusicalPosition {
			bar: 1,
			beat: 2,
			tick: 0
		}
	);
	assert_eq!(
		MusicalPosition::from_frames(96_000, beat, 4),
		MusicalPosition {
			bar: 2,
			beat: 1,
			tick: 0
		}
	);
	assert_eq!(
		MusicalPosition::from_frames(12_000, beat, 4),
		MusicalPosition {
			bar: 1,
			beat: 1,
			tick: TICKS_PER_BEAT / 2
		}
	);
	assert_eq!(
		MusicalPosition::from_frames(96_000, beat, 3).to_string(),
		"002.2.000"
	);
}

#[test]
fn transport_reports_musical_position() {
	let mut transport = Transport::new(48_000.0, 120.0, 4);

	transport.play();
	transport.advance(24_000 * 5);

	assert_eq!(
		transport.musical_position(),
		MusicalPosition {
			bar: 2,
			beat: 2,
			tick: 0
		}
	);
}

#[test]
fn master_output_is_published_for_analysis() {
	let (mut engine, mut handle) = synth_engine();

	handle.send(note_on());
	let output = render(&mut engine, 1_024);
	let mut analysis = Vec::new();

	assert_eq!(handle.drain_analysis(&mut analysis), 1_024);
	assert!((analysis[100] - (output[200] + output[201]) * 0.5).abs() < 1e-6);
	assert_eq!(handle.drain_analysis(&mut analysis), 0);
}
