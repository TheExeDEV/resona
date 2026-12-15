use std::sync::Arc;
use std::time::Instant;

use rtrb::{Consumer, Producer, RingBuffer};

use super::channel::{Channel, ChannelConfig};
use super::command::{Garbage, MixerTarget, PreviewRequest};
use super::grid::grid_events;
use super::{EngineCommand, EngineHandle, InsertChain, Telemetry, Transport};
use crate::config::Settings;
use crate::dsp::SmoothedValue;
use crate::dsp::units::db_to_gain;
use crate::instruments::{Metronome, MetronomeConfig, SynthConfig};
use crate::sound::AudioClip;

const ANALYSIS_BUFFERS: usize = 4;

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
	pub max_channels: usize,
	pub tempo_bpm: f32,
	pub beats_per_bar: u32,
	pub steps_per_beat: u32,
	pub pattern_steps: u32,
	pub master_gain: f32,
	pub gain_ramp_ms: f32,
	pub synth: SynthConfig,
	pub metronome: MetronomeConfig,
	pub sampler_voices: usize,
	pub sampler_release_ms: f32,
	pub analysis_capacity: usize,
}

impl EngineConfig {
	pub fn from_settings(settings: &Settings, format: StreamFormat) -> Self {
		let sample_rate = format.sample_rate as f32;
		let engine = &settings.engine;

		Self {
			format,
			max_block_frames: engine.max_block_frames.max(1),
			command_queue_capacity: engine.command_queue_capacity.max(1),
			max_channels: engine.max_channels.max(1),
			tempo_bpm: engine.tempo_bpm,
			beats_per_bar: engine.beats_per_bar,
			steps_per_beat: settings.sequencer.steps_per_beat.max(1),
			pattern_steps: settings.sequencer.pattern_steps.max(1),
			master_gain: db_to_gain(engine.master_gain_db),
			gain_ramp_ms: engine.gain_ramp_ms,
			synth: SynthConfig::from_settings(&settings.synth, sample_rate),
			metronome: MetronomeConfig::from_settings(&settings.metronome, sample_rate),
			sampler_voices: settings.sampler.voices,
			sampler_release_ms: settings.sampler.release_ms,
			analysis_capacity: settings.ui.spectrum_fft_size * ANALYSIS_BUFFERS,
		}
	}
}

pub fn create(config: EngineConfig) -> (Engine, EngineHandle) {
	let (command_producer, command_consumer) = RingBuffer::new(config.command_queue_capacity);
	let (garbage_producer, garbage_consumer) = RingBuffer::new(config.command_queue_capacity);
	let (analysis_producer, analysis_consumer) = RingBuffer::new(config.analysis_capacity.max(1));
	let telemetry = Arc::new(Telemetry::new(config.max_channels));
	let handle = EngineHandle::new(
		command_producer,
		garbage_consumer,
		analysis_consumer,
		Arc::clone(&telemetry),
		config.format.sample_rate as f32,
		config.max_channels,
		config.steps_per_beat,
	);

	(
		Engine::new(
			config,
			command_consumer,
			garbage_producer,
			analysis_producer,
			telemetry,
		),
		handle,
	)
}

#[derive(Debug)]
struct PreviewVoice {
	clip: Arc<AudioClip>,
	position: f64,
	end: usize,
	rate: f64,
}

#[derive(Debug)]
pub struct Engine {
	commands: Consumer<EngineCommand>,
	garbage: Producer<Garbage>,
	analysis: Producer<f32>,
	telemetry: Arc<Telemetry>,
	transport: Transport,
	metronome: Metronome,
	channels: Box<[Channel]>,
	master: InsertChain,
	master_gain: SmoothedValue,
	preview: Option<PreviewVoice>,
	sample_rate: f32,
	output_channels: usize,
	max_block_frames: usize,
	steps_per_beat: u32,
	pattern_steps: u32,
	bus_left: Box<[f32]>,
	bus_right: Box<[f32]>,
	click: Box<[f32]>,
}

impl Engine {
	fn new(
		config: EngineConfig,
		commands: Consumer<EngineCommand>,
		garbage: Producer<Garbage>,
		analysis: Producer<f32>,
		telemetry: Arc<Telemetry>,
	) -> Self {
		let sample_rate = config.format.sample_rate as f32;
		let ramp_samples = SmoothedValue::ramp_samples_for(config.gain_ramp_ms, sample_rate);
		let max_block_frames = config.max_block_frames.max(1);
		let channel_config = ChannelConfig {
			synth: config.synth,
			sampler_voices: config.sampler_voices,
			sampler_release_ms: config.sampler_release_ms,
			max_block_frames,
			gain_ramp_samples: ramp_samples,
		};
		let scratch = || vec![0.0; max_block_frames].into_boxed_slice();

		Self {
			commands,
			garbage,
			analysis,
			telemetry,
			transport: Transport::new(sample_rate, config.tempo_bpm, config.beats_per_bar),
			metronome: Metronome::new(config.metronome),
			channels: (0..config.max_channels.max(1))
				.map(|_| Channel::new(&channel_config))
				.collect(),
			master: InsertChain::default(),
			master_gain: SmoothedValue::new(config.master_gain, ramp_samples),
			preview: None,
			sample_rate,
			output_channels: config.format.channels.max(1),
			max_block_frames,
			steps_per_beat: config.steps_per_beat.max(1),
			pattern_steps: config.pattern_steps.max(1),
			bus_left: scratch(),
			bus_right: scratch(),
			click: scratch(),
		}
	}

	pub fn block_samples(&self) -> usize {
		self.max_block_frames * self.output_channels
	}

	pub fn channels(&self) -> usize {
		self.output_channels
	}

	pub fn transport(&self) -> &Transport {
		&self.transport
	}

	pub fn channel(&self, slot: usize) -> Option<&Channel> {
		self.channels.get(slot)
	}

	pub fn pattern_steps(&self) -> u32 {
		self.pattern_steps
	}

	pub fn render(&mut self, output: &mut [f32]) {
		let started = Instant::now();

		self.apply_commands();

		let block_samples = self.block_samples();

		for block in output.chunks_mut(block_samples) {
			self.render_block(block);
		}

		self.publish(output.len() / self.output_channels, started);
	}

	fn publish(&mut self, frames: usize, started: Instant) {
		let step = self.transport.is_playing().then(|| self.current_step());

		self.telemetry.publish_transport(
			self.transport.position_frames(),
			self.transport.is_playing(),
			step,
		);
		self.telemetry
			.publish_voices(self.channels.iter().map(Channel::active_voices).sum());
		self.telemetry
			.publish_preview(self.preview.as_ref().map(|voice| voice.position as u64));

		if frames > 0 {
			let budget = frames as f64 / f64::from(self.sample_rate);

			self.telemetry
				.accumulate_cpu_load((started.elapsed().as_secs_f64() / budget) as f32);
		}
	}

	fn step_frames(&self) -> f64 {
		self.transport.frames_per_beat() / f64::from(self.steps_per_beat)
	}

	fn current_step(&self) -> u32 {
		let step = (self.transport.position_frames() as f64 / self.step_frames()) as u64;

		(step % u64::from(self.pattern_steps)) as u32
	}

	fn apply_commands(&mut self) {
		while let Ok(command) = self.commands.pop() {
			self.apply(command);
		}
	}

	fn discard(&mut self, garbage: Garbage) {
		if let Err(rtrb::PushError::Full(garbage)) = self.garbage.push(garbage) {
			std::mem::forget(garbage);
		}
	}

	fn apply(&mut self, command: EngineCommand) {
		match command {
			EngineCommand::Play => self.transport.play(),
			EngineCommand::Pause => {
				self.transport.pause();
				self.channels.iter_mut().for_each(Channel::all_notes_off);
			}
			EngineCommand::Stop => {
				self.transport.stop();
				self.channels.iter_mut().for_each(Channel::all_notes_off);
			}
			EngineCommand::Seek(frame) => self.transport.seek(frame),
			EngineCommand::SetTempo(tempo) => self.transport.set_tempo(tempo),
			EngineCommand::SetMasterGain(gain) => self.master_gain.set_target(gain.max(0.0)),
			EngineCommand::SetMetronome(enabled) => self.metronome.set_enabled(enabled),
			EngineCommand::SetPatternLength(steps) => self.pattern_steps = steps.max(1),
			EngineCommand::AllNotesOff => self.channels.iter_mut().for_each(Channel::all_notes_off),
			EngineCommand::Preview(request) => self.start_preview(request),
			EngineCommand::SetInsert { target, index, unit } => {
				if let Some(mut old) = self.inserts(target).and_then(|chain| chain.replace(index, unit)) {
					old.retire();
					self.discard(Garbage::Effect(old));
				}
			}
			EngineCommand::SetInsertValues {
				target,
				index,
				values,
			} => {
				if let Some(chain) = self.inserts(target) {
					chain.set_values(index, &values);
				}
			}
			EngineCommand::SetInsertBypass {
				target,
				index,
				bypass,
			} => {
				if let Some(chain) = self.inserts(target) {
					chain.set_bypass(index, bypass);
				}
			}
			command => self.apply_channel(command),
		}
	}

	fn apply_channel(&mut self, command: EngineCommand) {
		let slot = match &command {
			EngineCommand::SetChannel { slot, .. }
			| EngineCommand::SetChannelGain { slot, .. }
			| EngineCommand::SetChannelPan { slot, .. }
			| EngineCommand::SetChannelMute { slot, .. }
			| EngineCommand::SetChannelSolo { slot, .. }
			| EngineCommand::SetWaveform { slot, .. }
			| EngineCommand::SetEnvelope { slot, .. }
			| EngineCommand::SetDrum { slot, .. }
			| EngineCommand::SetSample { slot, .. }
			| EngineCommand::SetRootNote { slot, .. }
			| EngineCommand::SetNotes { slot, .. }
			| EngineCommand::NoteOn { slot, .. }
			| EngineCommand::NoteOff { slot, .. } => *slot,
			_ => return,
		};

		let Some(channel) = self.channels.get_mut(slot) else {
			return;
		};

		let mut garbage: [Option<Garbage>; 2] = [None, None];

		match command {
			EngineCommand::SetChannel { kind, .. } => {
				channel.set_kind(kind);
				garbage[0] = non_empty_notes(channel.replace_notes(Box::new([])));
				garbage[1] = channel.set_sample(None).map(Garbage::Clip);

				for mut unit in channel.inserts.take_all() {
					unit.retire();

					if let Err(rtrb::PushError::Full(unit)) = self.garbage.push(Garbage::Effect(unit)) {
						std::mem::forget(unit);
					}
				}
			}
			EngineCommand::SetChannelGain { gain, .. } => channel.set_gain(gain),
			EngineCommand::SetChannelPan { pan, .. } => channel.set_pan(pan),
			EngineCommand::SetChannelMute { muted, .. } => channel.set_muted(muted),
			EngineCommand::SetChannelSolo { solo, .. } => channel.set_solo(solo),
			EngineCommand::SetWaveform { waveform, .. } => channel.set_waveform(waveform),
			EngineCommand::SetEnvelope { envelope, .. } => channel.set_envelope(envelope),
			EngineCommand::SetDrum { params, .. } => channel.set_drum(params),
			EngineCommand::SetSample { clip, .. } => garbage[0] = channel.set_sample(clip).map(Garbage::Clip),
			EngineCommand::SetRootNote { note, .. } => channel.set_root_note(note),
			EngineCommand::SetNotes { notes, .. } => {
				garbage[0] = non_empty_notes(channel.replace_notes(notes))
			}
			EngineCommand::NoteOn { note, velocity, .. } => channel.note_on(note, velocity),
			EngineCommand::NoteOff { note, .. } => channel.note_off(note),
			_ => {}
		}

		for item in garbage.into_iter().flatten() {
			self.discard(item);
		}
	}

	fn inserts(&mut self, target: MixerTarget) -> Option<&mut InsertChain> {
		match target {
			MixerTarget::Master => Some(&mut self.master),
			MixerTarget::Channel(slot) => self.channels.get_mut(slot).map(|channel| &mut channel.inserts),
		}
	}

	fn start_preview(&mut self, request: Option<PreviewRequest>) {
		if let Some(old) = self.preview.take() {
			self.discard(Garbage::Clip(old.clip));
		}

		self.preview = request.map(|request| {
			let end = request.end.min(request.clip.len());
			let rate = f64::from(request.clip.sample_rate()) / f64::from(self.sample_rate);

			PreviewVoice {
				position: request.start.min(end) as f64,
				end,
				rate,
				clip: request.clip,
			}
		});
	}

	fn render_block(&mut self, output: &mut [f32]) {
		let channels = self.output_channels;
		let frames = output.len() / channels;

		self.bus_left[..frames].fill(0.0);
		self.bus_right[..frames].fill(0.0);

		if self.transport.is_playing() {
			let start = self.transport.position_frames();
			let mut segment_start = 0;

			for (offset, index) in grid_events(start, frames, self.step_frames()) {
				self.render_channels(segment_start, offset);

				let step = (index % u64::from(self.pattern_steps)) as u32;
				let pattern_steps = self.pattern_steps;

				for channel in self.channels.iter_mut() {
					channel.trigger_step(step, pattern_steps);
				}

				segment_start = offset;
			}

			self.render_channels(segment_start, frames);
		} else {
			self.render_channels(0, frames);
		}

		self.render_metronome(frames);
		self.render_preview(frames);
		self.master
			.process(&mut self.bus_left[..frames], &mut self.bus_right[..frames]);
		self.write_output(output, frames);
		self.transport.advance(frames);
	}

	fn render_channels(&mut self, from: usize, to: usize) {
		if from >= to {
			return;
		}

		let any_solo = self.channels.iter().any(Channel::is_solo);
		let bus_left = &mut self.bus_left[from..to];
		let bus_right = &mut self.bus_right[from..to];

		for (slot, channel) in self.channels.iter_mut().enumerate() {
			if !channel.is_active() {
				continue;
			}

			let audible = !any_solo || channel.is_solo();
			let peak = channel.render_into(bus_left, bus_right, audible);

			self.telemetry.accumulate_channel(slot, peak);
		}
	}

	fn render_metronome(&mut self, frames: usize) {
		let click = &mut self.click[..frames];
		click.fill(0.0);

		if self.transport.is_playing() {
			self.metronome.render(
				click,
				self.transport.position_frames(),
				self.transport.frames_per_beat(),
				self.transport.beats_per_bar(),
			);
		} else {
			self.metronome.render_tail(click);
		}

		for ((left, right), &sample) in self
			.bus_left
			.iter_mut()
			.zip(self.bus_right.iter_mut())
			.zip(click.iter())
		{
			*left += sample;
			*right += sample;
		}
	}

	fn render_preview(&mut self, frames: usize) {
		let Some(voice) = &mut self.preview else {
			return;
		};

		let mut finished = false;

		for (left, right) in self.bus_left[..frames]
			.iter_mut()
			.zip(self.bus_right[..frames].iter_mut())
		{
			let index = voice.position as usize;

			if index >= voice.end {
				finished = true;

				break;
			}

			let (left_sample, right_sample) = voice.clip.frame(index);
			*left += left_sample;
			*right += right_sample;
			voice.position += voice.rate;
		}

		if finished && let Some(voice) = self.preview.take() {
			self.discard(Garbage::Clip(voice.clip));
		}
	}

	fn write_output(&mut self, output: &mut [f32], frames: usize) {
		let channels = self.output_channels;
		let mut peak_left: f32 = 0.0;
		let mut peak_right: f32 = 0.0;

		for (index, frame) in output.chunks_exact_mut(channels).enumerate().take(frames) {
			let gain = self.master_gain.tick();
			let left = self.bus_left[index] * gain;
			let right = self.bus_right[index] * gain;

			peak_left = peak_left.max(left.abs());
			peak_right = peak_right.max(right.abs());
			self.click[index] = (left + right) * 0.5;

			if channels == 1 {
				frame[0] = (left + right) * 0.5;
			} else {
				frame[0] = left;
				frame[1] = right;
				frame[2..].fill(0.0);
			}
		}

		output[frames * channels..].fill(0.0);
		self.telemetry.accumulate_master(peak_left, peak_right);
		self.publish_analysis(frames);
	}

	fn publish_analysis(&mut self, frames: usize) {
		let writable = self.analysis.slots().min(frames);

		if let Ok(mut chunk) = self.analysis.write_chunk(writable) {
			let (first, second) = chunk.as_mut_slices();
			let split = first.len();

			first.copy_from_slice(&self.click[..split]);
			second.copy_from_slice(&self.click[split..writable]);
			chunk.commit_all();
		}
	}
}

fn non_empty_notes(notes: Box<[super::Note]>) -> Option<Garbage> {
	(!notes.is_empty()).then_some(Garbage::Notes(notes))
}
