use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};

pub const NO_STEP: u32 = u32::MAX;

#[derive(Debug)]
pub struct Telemetry {
	playhead_frames: AtomicU64,
	playing: AtomicBool,
	active_voices: AtomicU32,
	step: AtomicU32,
	master_peaks: [AtomicU32; 2],
	channel_peaks: Box<[AtomicU32]>,
	cpu_load: AtomicU32,
	preview_frame: AtomicU64,
	previewing: AtomicBool,
}

impl Telemetry {
	pub fn new(channels: usize) -> Self {
		Self {
			playhead_frames: AtomicU64::new(0),
			playing: AtomicBool::new(false),
			active_voices: AtomicU32::new(0),
			step: AtomicU32::new(NO_STEP),
			master_peaks: [AtomicU32::new(0), AtomicU32::new(0)],
			channel_peaks: (0..channels).map(|_| AtomicU32::new(0)).collect(),
			cpu_load: AtomicU32::new(0),
			preview_frame: AtomicU64::new(0),
			previewing: AtomicBool::new(false),
		}
	}

	pub fn playhead_frames(&self) -> u64 {
		self.playhead_frames.load(Ordering::Relaxed)
	}

	pub fn is_playing(&self) -> bool {
		self.playing.load(Ordering::Relaxed)
	}

	pub fn active_voices(&self) -> u32 {
		self.active_voices.load(Ordering::Relaxed)
	}

	pub fn step(&self) -> Option<u32> {
		let step = self.step.load(Ordering::Relaxed);

		(step != NO_STEP).then_some(step)
	}

	pub fn preview_frame(&self) -> Option<u64> {
		self.previewing
			.load(Ordering::Relaxed)
			.then(|| self.preview_frame.load(Ordering::Relaxed))
	}

	pub fn take_master_peaks(&self) -> [f32; 2] {
		[take(&self.master_peaks[0]), take(&self.master_peaks[1])]
	}

	pub fn take_peak(&self) -> f32 {
		let [left, right] = self.take_master_peaks();

		left.max(right)
	}

	pub fn take_channel_peak(&self, slot: usize) -> f32 {
		self.channel_peaks.get(slot).map_or(0.0, take)
	}

	pub fn take_cpu_load(&self) -> f32 {
		take(&self.cpu_load)
	}

	pub(super) fn publish_transport(&self, playhead_frames: u64, playing: bool, step: Option<u32>) {
		self.playhead_frames.store(playhead_frames, Ordering::Relaxed);
		self.playing.store(playing, Ordering::Relaxed);
		self.step.store(step.unwrap_or(NO_STEP), Ordering::Relaxed);
	}

	pub(super) fn publish_voices(&self, active_voices: usize) {
		let count = u32::try_from(active_voices).unwrap_or(u32::MAX);

		self.active_voices.store(count, Ordering::Relaxed);
	}

	pub(super) fn publish_preview(&self, frame: Option<u64>) {
		self.previewing.store(frame.is_some(), Ordering::Relaxed);
		self.preview_frame.store(frame.unwrap_or(0), Ordering::Relaxed);
	}

	pub(super) fn accumulate_master(&self, left: f32, right: f32) {
		accumulate(&self.master_peaks[0], left);
		accumulate(&self.master_peaks[1], right);
	}

	pub(super) fn accumulate_channel(&self, slot: usize, peak: f32) {
		if let Some(cell) = self.channel_peaks.get(slot) {
			accumulate(cell, peak);
		}
	}

	pub(super) fn accumulate_cpu_load(&self, load: f32) {
		accumulate(&self.cpu_load, load);
	}
}

impl Default for Telemetry {
	fn default() -> Self {
		Self::new(0)
	}
}

fn take(cell: &AtomicU32) -> f32 {
	f32::from_bits(cell.swap(0, Ordering::Relaxed))
}

fn accumulate(cell: &AtomicU32, value: f32) {
	if value.is_finite() && value > 0.0 {
		cell.fetch_max(value.to_bits(), Ordering::Relaxed);
	}
}
