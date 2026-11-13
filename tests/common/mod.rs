#![allow(dead_code)]

use resona::config::Settings;
use resona::engine::{self, Engine, EngineConfig, EngineHandle, StreamFormat};

pub const SAMPLE_RATE: u32 = 48_000;
pub const CHANNELS: usize = 2;

pub fn format() -> StreamFormat {
	StreamFormat {
		sample_rate: SAMPLE_RATE,
		channels: CHANNELS,
	}
}

pub fn config() -> EngineConfig {
	EngineConfig::from_settings(&Settings::default(), format())
}

pub fn engine() -> (Engine, EngineHandle) {
	engine::create(config())
}

pub fn render(engine: &mut Engine, frames: usize) -> Vec<f32> {
	let mut buffer = vec![0.0; frames * engine.channels()];
	engine.render(&mut buffer);
	buffer
}

pub fn peak(samples: &[f32]) -> f32 {
	samples.iter().fold(0.0, |peak, sample| peak.max(sample.abs()))
}

pub fn rms(samples: &[f32]) -> f32 {
	if samples.is_empty() {
		return 0.0;
	}

	(samples.iter().map(|sample| sample * sample).sum::<f32>() / samples.len() as f32).sqrt()
}
