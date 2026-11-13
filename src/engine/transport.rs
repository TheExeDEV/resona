use std::fmt;
use std::ops::RangeInclusive;

pub const TEMPO_RANGE: RangeInclusive<f32> = 10.0..=999.0;

pub const TICKS_PER_BEAT: u32 = 960;

const SECONDS_PER_MINUTE: f64 = 60.0;

pub fn frames_per_beat(sample_rate: f32, tempo_bpm: f32) -> f64 {
	f64::from(sample_rate) * SECONDS_PER_MINUTE / f64::from(tempo_bpm)
}

#[derive(Clone, Debug)]
pub struct Transport {
	sample_rate: f32,
	tempo_bpm: f32,
	beats_per_bar: u32,
	frames_per_beat: f64,
	position_frames: u64,
	playing: bool,
}

impl Transport {
	pub fn new(sample_rate: f32, tempo_bpm: f32, beats_per_bar: u32) -> Self {
		let mut transport = Self {
			sample_rate,
			tempo_bpm: 0.0,
			beats_per_bar: beats_per_bar.max(1),
			frames_per_beat: 0.0,
			position_frames: 0,
			playing: false,
		};
		transport.set_tempo(tempo_bpm);

		transport
	}

	pub fn play(&mut self) {
		self.playing = true;
	}

	pub fn pause(&mut self) {
		self.playing = false;
	}

	pub fn stop(&mut self) {
		self.playing = false;
		self.position_frames = 0;
	}

	pub fn seek(&mut self, frame: u64) {
		self.position_frames = frame;
	}

	pub fn set_tempo(&mut self, tempo_bpm: f32) {
		let fallback = *TEMPO_RANGE.start();
		let tempo = if tempo_bpm.is_finite() {
			tempo_bpm
		} else {
			fallback
		};

		self.tempo_bpm = tempo.clamp(*TEMPO_RANGE.start(), *TEMPO_RANGE.end());
		self.frames_per_beat = frames_per_beat(self.sample_rate, self.tempo_bpm);
	}

	pub fn advance(&mut self, frames: usize) {
		if self.playing {
			self.position_frames += frames as u64;
		}
	}

	pub fn is_playing(&self) -> bool {
		self.playing
	}

	pub fn position_frames(&self) -> u64 {
		self.position_frames
	}

	pub fn tempo_bpm(&self) -> f32 {
		self.tempo_bpm
	}

	pub fn beats_per_bar(&self) -> u32 {
		self.beats_per_bar
	}

	pub fn frames_per_beat(&self) -> f64 {
		self.frames_per_beat
	}

	pub fn sample_rate(&self) -> f32 {
		self.sample_rate
	}

	pub fn musical_position(&self) -> MusicalPosition {
		MusicalPosition::from_frames(self.position_frames, self.frames_per_beat, self.beats_per_bar)
	}
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MusicalPosition {
	pub bar: u64,
	pub beat: u32,
	pub tick: u32,
}

impl MusicalPosition {
	pub fn from_frames(frames: u64, frames_per_beat: f64, beats_per_bar: u32) -> Self {
		if frames_per_beat <= 0.0 {
			return Self {
				bar: 1,
				beat: 1,
				tick: 0,
			};
		}

		let beats = frames as f64 / frames_per_beat;
		let whole_beats = beats.floor() as u64;
		let beats_per_bar = u64::from(beats_per_bar.max(1));
		let tick = ((beats - beats.floor()) * f64::from(TICKS_PER_BEAT)) as u32;

		Self {
			bar: whole_beats / beats_per_bar + 1,
			beat: (whole_beats % beats_per_bar) as u32 + 1,
			tick: tick.min(TICKS_PER_BEAT - 1),
		}
	}
}

impl fmt::Display for MusicalPosition {
	fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
		write!(formatter, "{:03}.{}.{:03}", self.bar, self.beat, self.tick)
	}
}
