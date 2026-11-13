use crate::config::MetronomeSettings;
use crate::dsp::units::db_to_gain;
use crate::dsp::{Oscillator, Waveform};

const CLICK_END_LEVEL: f32 = 0.001;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MetronomeConfig {
	pub sample_rate: f32,
	pub enabled: bool,
	pub click_frequency_hz: f32,
	pub accent_frequency_hz: f32,
	pub click_duration_seconds: f32,
	pub gain: f32,
}

impl MetronomeConfig {
	pub fn from_settings(settings: &MetronomeSettings, sample_rate: f32) -> Self {
		Self {
			sample_rate,
			enabled: settings.enabled,
			click_frequency_hz: settings.click_frequency_hz,
			accent_frequency_hz: settings.accent_frequency_hz,
			click_duration_seconds: settings.click_duration_ms * 0.001,
			gain: db_to_gain(settings.gain_db),
		}
	}
}

#[derive(Debug)]
pub struct Metronome {
	config: MetronomeConfig,
	oscillator: Oscillator,
	click_samples: u32,
	decay: f32,
	remaining: u32,
	level: f32,
}

impl Metronome {
	pub fn new(config: MetronomeConfig) -> Self {
		let click_samples = (config.click_duration_seconds * config.sample_rate).max(1.0) as u32;

		Self {
			config,
			oscillator: Oscillator::default(),
			click_samples,
			decay: CLICK_END_LEVEL.powf(1.0 / click_samples as f32),
			remaining: 0,
			level: 0.0,
		}
	}

	pub fn set_enabled(&mut self, enabled: bool) {
		self.config.enabled = enabled;
	}

	pub fn is_enabled(&self) -> bool {
		self.config.enabled
	}

	pub fn render(&mut self, output: &mut [f32], start_frame: u64, frames_per_beat: f64, beats_per_bar: u32) {
		if !self.config.enabled || frames_per_beat <= 0.0 {
			self.render_tail(output);

			return;
		}

		let end_frame = start_frame + output.len() as u64;
		let mut beat = first_beat_at_or_after(start_frame, frames_per_beat);
		let mut offset = 0;

		loop {
			let trigger_frame = beat_start_frame(beat, frames_per_beat);

			if trigger_frame >= end_frame {
				break;
			}

			let trigger_offset = (trigger_frame - start_frame) as usize;

			self.render_tail(&mut output[offset..trigger_offset]);
			self.trigger(beat.is_multiple_of(u64::from(beats_per_bar.max(1))));

			offset = trigger_offset;
			beat += 1;
		}

		self.render_tail(&mut output[offset..]);
	}

	pub fn render_tail(&mut self, output: &mut [f32]) {
		for sample in output.iter_mut() {
			if self.remaining == 0 {
				return;
			}

			*sample += self.oscillator.tick(Waveform::Sine) * self.level;
			self.level *= self.decay;
			self.remaining -= 1;
		}
	}

	fn trigger(&mut self, accent: bool) {
		let frequency = if accent {
			self.config.accent_frequency_hz
		} else {
			self.config.click_frequency_hz
		};

		self.oscillator.reset();
		self.oscillator.set_frequency(frequency, self.config.sample_rate);
		self.remaining = self.click_samples;
		self.level = self.config.gain;
	}
}

fn first_beat_at_or_after(frame: u64, frames_per_beat: f64) -> u64 {
	if frame == 0 {
		return 0;
	}

	((frame - 1) as f64 / frames_per_beat).floor() as u64 + 1
}

fn beat_start_frame(beat: u64, frames_per_beat: f64) -> u64 {
	(beat as f64 * frames_per_beat).ceil() as u64
}
