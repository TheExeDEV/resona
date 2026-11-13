use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};

#[derive(Debug, Default)]
pub struct Telemetry {
	playhead_frames: AtomicU64,
	playing: AtomicBool,
	active_voices: AtomicU32,
	peak: AtomicU32,
}

impl Telemetry {
	pub fn playhead_frames(&self) -> u64 {
		self.playhead_frames.load(Ordering::Relaxed)
	}

	pub fn is_playing(&self) -> bool {
		self.playing.load(Ordering::Relaxed)
	}

	pub fn active_voices(&self) -> u32 {
		self.active_voices.load(Ordering::Relaxed)
	}

	pub fn take_peak(&self) -> f32 {
		f32::from_bits(self.peak.swap(0, Ordering::Relaxed))
	}

	pub(super) fn publish_transport(&self, playhead_frames: u64, playing: bool) {
		self.playhead_frames.store(playhead_frames, Ordering::Relaxed);
		self.playing.store(playing, Ordering::Relaxed);
	}

	pub(super) fn publish_voices(&self, active_voices: usize) {
		let count = u32::try_from(active_voices).unwrap_or(u32::MAX);

		self.active_voices.store(count, Ordering::Relaxed);
	}

	pub(super) fn accumulate_peak(&self, peak: f32) {
		if peak.is_finite() && peak > 0.0 {
			self.peak.fetch_max(peak.to_bits(), Ordering::Relaxed);
		}
	}
}
