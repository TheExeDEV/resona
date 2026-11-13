use crate::config::Settings;
use crate::dsp::units::db_to_gain;
use crate::engine::{self, EngineCommand, EngineConfig, StreamFormat, frames_per_beat};
use crate::project::Project;
use crate::sound::AudioClip;

const EXPORT_CHANNELS: usize = 2;
const RENDER_BLOCK_FRAMES: usize = 4096;

pub fn render_pattern(settings: &Settings, project: &Project, loops: u32, tail_seconds: f32) -> AudioClip {
	let sample_rate = project.sample_rate().round().max(1.0) as u32;
	let mut commands = Vec::new();

	project.sync_all(&mut commands);
	commands.push(EngineCommand::SetTempo(settings.engine.tempo_bpm));
	commands.push(EngineCommand::SetMasterGain(db_to_gain(
		settings.engine.master_gain_db,
	)));
	commands.push(EngineCommand::Play);

	let mut config = EngineConfig::from_settings(
		settings,
		StreamFormat {
			sample_rate,
			channels: EXPORT_CHANNELS,
		},
	);
	config.metronome.enabled = false;
	config.command_queue_capacity = config.command_queue_capacity.max(commands.len() + 1);
	config.max_channels = config.max_channels.max(
		project
			.channels()
			.iter()
			.map(|channel| channel.slot + 1)
			.max()
			.unwrap_or(1),
	);

	let (mut renderer, mut handle) = engine::create(config);

	for command in commands {
		handle.send(command);
	}

	let step_frames =
		frames_per_beat(sample_rate as f32, settings.engine.tempo_bpm) / f64::from(project.steps_per_beat());
	let pattern_frames =
		(step_frames * f64::from(project.pattern_steps()) * f64::from(loops.max(1))).ceil() as usize;
	let tail_frames = (tail_seconds.max(0.0) * sample_rate as f32) as usize;
	let mut output = Vec::with_capacity((pattern_frames + tail_frames) * EXPORT_CHANNELS);

	render_frames(&mut renderer, &mut handle, pattern_frames, &mut output);
	handle.send(EngineCommand::Stop);
	render_frames(&mut renderer, &mut handle, tail_frames, &mut output);

	AudioClip::from_interleaved(sample_rate, EXPORT_CHANNELS, &output)
}

fn render_frames(
	renderer: &mut engine::Engine,
	handle: &mut engine::EngineHandle,
	frames: usize,
	output: &mut Vec<f32>,
) {
	let mut block = vec![0.0; RENDER_BLOCK_FRAMES * EXPORT_CHANNELS];
	let mut remaining = frames;

	while remaining > 0 {
		let length = remaining.min(RENDER_BLOCK_FRAMES) * EXPORT_CHANNELS;

		renderer.render(&mut block[..length]);
		output.extend_from_slice(&block[..length]);
		handle.collect_garbage();
		remaining -= length / EXPORT_CHANNELS;
	}
}
