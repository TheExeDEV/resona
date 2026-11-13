use std::ops::Range;

use super::AudioClip;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct WaveformSummary {
	block_frames: usize,
	blocks: Vec<(f32, f32)>,
}

impl WaveformSummary {
	pub fn new(clip: &AudioClip, block_frames: usize) -> Self {
		let block_frames = block_frames.max(1);
		let blocks = clip
			.left()
			.chunks(block_frames)
			.zip(clip.right().chunks(block_frames))
			.map(|(left, right)| min_max(left.iter().chain(right)))
			.collect();

		Self { block_frames, blocks }
	}

	pub fn block_frames(&self) -> usize {
		self.block_frames
	}

	pub fn range(&self, clip: &AudioClip, frames: Range<usize>) -> (f32, f32) {
		let frames = clip.clamp_range(frames);

		if frames.is_empty() {
			return (0.0, 0.0);
		}

		if frames.len() < self.block_frames * 2 || self.blocks.is_empty() {
			let left = &clip.left()[frames.clone()];
			let right = &clip.right()[frames];

			return min_max(left.iter().chain(right));
		}

		let first = frames.start / self.block_frames;
		let last = frames.end.div_ceil(self.block_frames).min(self.blocks.len());

		self.blocks[first..last]
			.iter()
			.fold((f32::MAX, f32::MIN), |(low, high), &(block_low, block_high)| {
				(low.min(block_low), high.max(block_high))
			})
	}
}

fn min_max<'a>(samples: impl Iterator<Item = &'a f32>) -> (f32, f32) {
	let (low, high) = samples.fold((f32::MAX, f32::MIN), |(low, high), &sample| {
		(low.min(sample), high.max(sample))
	});

	if low > high { (0.0, 0.0) } else { (low, high) }
}
