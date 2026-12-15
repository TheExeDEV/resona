use std::time::Instant;

use crate::audio::{AudioError, AudioInput, InputInfo};
use crate::config::RecordingSettings;
use crate::sound::AudioClip;

const LIVE_PEAK_FRAMES: usize = 480;

#[derive(Debug)]
pub struct Recorder {
	input: AudioInput,
	samples: Vec<f32>,
	started: Instant,
	peaks: Vec<f32>,
	block_peak: f32,
	block_frames: usize,
}

impl Recorder {
	pub fn start(settings: &RecordingSettings) -> Result<Self, AudioError> {
		Ok(Self {
			input: AudioInput::open(settings)?,
			samples: Vec::new(),
			started: Instant::now(),
			peaks: Vec::new(),
			block_peak: 0.0,
			block_frames: 0,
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

		let channels = usize::from(self.input.info().channels).max(1);

		for frame in self.samples[before..].chunks(channels) {
			let peak = frame.iter().fold(0.0f32, |peak, sample| peak.max(sample.abs()));

			self.block_peak = self.block_peak.max(peak);
			self.block_frames += 1;

			if self.block_frames >= LIVE_PEAK_FRAMES {
				self.peaks.push(self.block_peak);
				self.block_peak = 0.0;
				self.block_frames = 0;
			}
		}

		self.samples[before..]
			.iter()
			.fold(0.0f32, |peak, sample| peak.max(sample.abs()))
	}

	pub fn drain_peaks(&mut self, into: &mut Vec<f32>) {
		into.append(&mut self.peaks);
	}

	pub fn finish(mut self) -> AudioClip {
		self.poll();

		let info = self.input.info();

		AudioClip::from_interleaved(info.sample_rate, usize::from(info.channels), &self.samples)
	}
}
