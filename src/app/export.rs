use crate::config::Settings;
use crate::engine::{self, EngineCommand, EngineConfig, StreamFormat, frames_per_beat};
use crate::project::Project;
use crate::sound::AudioClip;

const EXPORT_CHANNELS: usize = 2;
const RENDER_BLOCK_FRAMES: usize = 4096;

pub fn render_project(settings: &Settings, project: &Project, loops: u32, tail_seconds: f32) -> AudioClip {
	let sample_rate = project.sample_rate().round().max(1.0) as u32;
	let mut commands = Vec::new();

	project.sync_all(&mut commands);
	commands.push(EngineCommand::Play);

	let mut config = EngineConfig::from_settings(
		settings,
		StreamFormat {
			sample_rate,
			channels: EXPORT_CHANNELS,
		},
	);
	config.metronome.enabled = false;
	config.tempo_bpm = project.tempo_bpm();
	config.steps_per_beat = project.steps_per_beat();
	config.command_queue_capacity = config.command_queue_capacity.max(commands.len() + 1);
	config.max_channels = config.max_channels.max(project.max_channels());

	let (mut renderer, mut handle) = engine::create(config);

	for command in commands {
		handle.send(command);
	}

	let step_frames =
		frames_per_beat(sample_rate as f32, project.tempo_bpm()) / f64::from(project.steps_per_beat());
	let loop_frames = step_frames * f64::from(project.loop_steps()) * f64::from(loops.max(1));
	let tail_frames = (tail_seconds.max(0.0) * sample_rate as f32) as usize;
	let pattern_frames = loop_frames.ceil() as usize;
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
