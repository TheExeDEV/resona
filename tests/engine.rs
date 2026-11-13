mod common;

use common::{CHANNELS, SAMPLE_RATE, peak, render, rms};
use resona::dsp::Waveform;
use resona::engine::{
	self, EngineCommand, EngineConfig, MusicalPosition, TICKS_PER_BEAT, Transport, frames_per_beat,
};

const NOTE: u8 = 69;

fn note_on() -> EngineCommand {
	EngineCommand::NoteOn {
		note: NOTE,
		velocity: 1.0,
	}
}

#[test]
fn idle_engine_renders_silence() {
	let (mut engine, _handle) = common::engine();

	assert!(render(&mut engine, 1_024).iter().all(|&sample| sample == 0.0));
}

#[test]
fn note_reaches_every_channel() {
	let (mut engine, mut handle) = common::engine();

	assert!(handle.send(note_on()));

	let output = render(&mut engine, 4_800);

	assert!(rms(&output) > 0.0);

	for frame in output.chunks_exact(CHANNELS) {
		assert!(frame.iter().all(|&sample| sample == frame[0]));
	}

	assert_eq!(handle.telemetry().active_voices(), 1);
	assert!(handle.telemetry().take_peak() > 0.0);
	assert_eq!(handle.telemetry().take_peak(), 0.0);
}

#[test]
fn note_off_returns_to_silence() {
	let (mut engine, mut handle) = common::engine();

	handle.send(note_on());
	render(&mut engine, 2_400);
	handle.send(EngineCommand::NoteOff { note: NOTE });
	render(&mut engine, SAMPLE_RATE as usize);

	assert_eq!(handle.telemetry().active_voices(), 0);
	assert!(render(&mut engine, 256).iter().all(|&sample| sample == 0.0));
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

	handle.send(EngineCommand::Play);
	handle.send(note_on());

	let output = render(&mut engine, 1_000);

	assert_eq!(engine.block_samples(), 64 * CHANNELS);
	assert_eq!(handle.telemetry().playhead_frames(), 1_000);
	assert!(rms(&output[output.len() - 128..]) > 0.0);
}

#[test]
fn master_gain_ramps_to_silence() {
	let (mut engine, mut handle) = common::engine();

	handle.send(note_on());
	handle.send(EngineCommand::SetMasterGain(0.0));
	render(&mut engine, SAMPLE_RATE as usize / 10);

	assert_eq!(peak(&render(&mut engine, 512)), 0.0);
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
	let (mut engine, mut handle) = common::engine();

	handle.send(EngineCommand::SetWaveform(Waveform::Triangle));
	render(&mut engine, 16);

	assert_eq!(engine.synth().waveform(), Waveform::Triangle);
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
