use std::time::Instant;

use crate::audio::{AudioError, AudioInput, InputInfo};
use crate::config::RecordingSettings;
use crate::sound::AudioClip;

#[derive(Debug)]
pub struct Recorder {
	input: AudioInput,
	samples: Vec<f32>,
	started: Instant,
}

impl Recorder {
	pub fn start(settings: &RecordingSettings) -> Result<Self, AudioError> {
		Ok(Self {
			input: AudioInput::open(settings)?,
			samples: Vec::new(),
			started: Instant::now(),
		})
	}

	pub fn info(&self) -> &InputInfo {
		self.input.info()
	}

	pub fn seconds(&self) -> f64 {
		self.started.elapsed().as_secs_f64()
	}

	pub fn poll(&mut self) -> f32 {
		let before = self.samples.len();

		self.input.drain_into(&mut self.samples);

		self.samples[before..]
			.iter()
			.fold(0.0f32, |peak, sample| peak.max(sample.abs()))
	}

	pub fn finish(mut self) -> AudioClip {
		self.poll();

		let info = self.input.info();

		AudioClip::from_interleaved(info.sample_rate, usize::from(info.channels), &self.samples)
	}
}
