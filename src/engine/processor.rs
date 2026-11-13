use std::sync::Arc;

use rtrb::{Consumer, RingBuffer};

use super::{EngineCommand, EngineHandle, Telemetry, Transport};
use crate::config::Settings;
use crate::dsp::SmoothedValue;
use crate::dsp::units::db_to_gain;
use crate::instruments::{Metronome, MetronomeConfig, Synth, SynthConfig};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StreamFormat {
	pub sample_rate: u32,
	pub channels: usize,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EngineConfig {
	pub format: StreamFormat,
	pub max_block_frames: usize,
	pub command_queue_capacity: usize,
	pub tempo_bpm: f32,
	pub beats_per_bar: u32,
	pub master_gain: f32,
	pub gain_ramp_ms: f32,
	pub synth: SynthConfig,
	pub metronome: MetronomeConfig,
}

impl EngineConfig {
	pub fn from_settings(settings: &Settings, format: StreamFormat) -> Self {
		let sample_rate = format.sample_rate as f32;
		let engine = &settings.engine;

		Self {
			format,
			max_block_frames: engine.max_block_frames.max(1),
			command_queue_capacity: engine.command_queue_capacity.max(1),
			tempo_bpm: engine.tempo_bpm,
			beats_per_bar: engine.beats_per_bar,
			master_gain: db_to_gain(engine.master_gain_db),
			gain_ramp_ms: engine.gain_ramp_ms,
			synth: SynthConfig::from_settings(&settings.synth, sample_rate),
			metronome: MetronomeConfig::from_settings(&settings.metronome, sample_rate),
		}
	}
}

pub fn create(config: EngineConfig) -> (Engine, EngineHandle) {
	let (producer, consumer) = RingBuffer::new(config.command_queue_capacity);
	let telemetry = Arc::new(Telemetry::default());
	let handle = EngineHandle::new(producer, Arc::clone(&telemetry), config.format.sample_rate as f32);

	(Engine::new(config, consumer, telemetry), handle)
}

#[derive(Debug)]
pub struct Engine {
	commands: Consumer<EngineCommand>,
	telemetry: Arc<Telemetry>,
	transport: Transport,
	synth: Synth,
	metronome: Metronome,
	master_gain: SmoothedValue,
	channels: usize,
	max_block_frames: usize,
	mix: Box<[f32]>,
}

impl Engine {
	fn new(config: EngineConfig, commands: Consumer<EngineCommand>, telemetry: Arc<Telemetry>) -> Self {
		let sample_rate = config.format.sample_rate as f32;
		let ramp_samples = SmoothedValue::ramp_samples_for(config.gain_ramp_ms, sample_rate);
		let max_block_frames = config.max_block_frames.max(1);

		Self {
			commands,
			telemetry,
			transport: Transport::new(sample_rate, config.tempo_bpm, config.beats_per_bar),
			synth: Synth::new(config.synth),
			metronome: Metronome::new(config.metronome),
			master_gain: SmoothedValue::new(config.master_gain, ramp_samples),
			channels: config.format.channels.max(1),
			max_block_frames,
			mix: vec![0.0; max_block_frames].into_boxed_slice(),
		}
	}

	pub fn block_samples(&self) -> usize {
		self.max_block_frames * self.channels
	}

	pub fn channels(&self) -> usize {
		self.channels
	}

	pub fn transport(&self) -> &Transport {
		&self.transport
	}

	pub fn synth(&self) -> &Synth {
		&self.synth
	}

	pub fn render(&mut self, output: &mut [f32]) {
		self.apply_commands();

		let block_samples = self.block_samples();

		for block in output.chunks_mut(block_samples) {
			self.render_block(block);
		}

		self.telemetry
			.publish_transport(self.transport.position_frames(), self.transport.is_playing());
		self.telemetry.publish_voices(self.synth.active_voices());
	}

	fn apply_commands(&mut self) {
		while let Ok(command) = self.commands.pop() {
			self.apply(command);
		}
	}

	fn apply(&mut self, command: EngineCommand) {
		match command {
			EngineCommand::Play => self.transport.play(),
			EngineCommand::Pause => self.transport.pause(),
			EngineCommand::Stop => self.transport.stop(),
			EngineCommand::Seek(frame) => self.transport.seek(frame),
			EngineCommand::SetTempo(tempo) => self.transport.set_tempo(tempo),
			EngineCommand::SetMasterGain(gain) => self.master_gain.set_target(gain.max(0.0)),
			EngineCommand::SetMetronome(enabled) => self.metronome.set_enabled(enabled),
			EngineCommand::NoteOn { note, velocity } => self.synth.note_on(note, velocity),
			EngineCommand::NoteOff { note } => self.synth.note_off(note),
			EngineCommand::AllNotesOff => self.synth.all_notes_off(),
			EngineCommand::SetWaveform(waveform) => self.synth.set_waveform(waveform),
			EngineCommand::SetEnvelope(envelope) => self.synth.set_envelope(envelope),
		}
	}

	fn render_block(&mut self, output: &mut [f32]) {
		let channels = self.channels;
		let frames = output.len() / channels;
		let mix = &mut self.mix[..frames];

		mix.fill(0.0);
		self.synth.render(mix);

		if self.transport.is_playing() {
			let transport = &self.transport;

			self.metronome.render(
				mix,
				transport.position_frames(),
				transport.frames_per_beat(),
				transport.beats_per_bar(),
			);
		} else {
			self.metronome.render_tail(mix);
		}

		self.transport.advance(frames);

		let mut peak: f32 = 0.0;

		for (frame, &sample) in output.chunks_exact_mut(channels).zip(mix.iter()) {
			let value = sample * self.master_gain.tick();

			peak = peak.max(value.abs());
			frame.fill(value);
		}

		output[frames * channels..].fill(0.0);

		self.telemetry.accumulate_peak(peak);
	}
}
