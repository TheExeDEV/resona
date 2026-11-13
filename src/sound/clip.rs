use std::ops::Range;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct AudioClip {
	sample_rate: u32,
	left: Vec<f32>,
	right: Vec<f32>,
}

impl AudioClip {
	pub fn new(sample_rate: u32) -> Self {
		Self {
			sample_rate,
			left: Vec::new(),
			right: Vec::new(),
		}
	}

	pub fn from_channels(sample_rate: u32, mut left: Vec<f32>, mut right: Vec<f32>) -> Self {
		let length = left.len().max(right.len());
		left.resize(length, 0.0);
		right.resize(length, 0.0);

		Self {
			sample_rate,
			left,
			right,
		}
	}

	pub fn from_interleaved(sample_rate: u32, channels: usize, samples: &[f32]) -> Self {
		let mut clip = Self::new(sample_rate);
		clip.push_interleaved(samples, channels);

		clip
	}

	pub fn silence(sample_rate: u32, frames: usize) -> Self {
		Self::from_channels(sample_rate, vec![0.0; frames], vec![0.0; frames])
	}

	pub fn push_interleaved(&mut self, samples: &[f32], channels: usize) {
		let channels = channels.max(1);
		let frames = samples.len() / channels;

		self.left.reserve(frames);
		self.right.reserve(frames);

		for frame in samples.chunks_exact(channels) {
			let left = frame[0];
			let right = if channels > 1 { frame[1] } else { left };

			self.left.push(left);
			self.right.push(right);
		}
	}

	pub fn push_frames(&mut self, left: &[f32], right: &[f32]) {
		self.left.extend_from_slice(left);
		self.right.extend_from_slice(right);
	}

	pub fn sample_rate(&self) -> u32 {
		self.sample_rate
	}

	pub fn len(&self) -> usize {
		self.left.len()
	}

	pub fn is_empty(&self) -> bool {
		self.left.is_empty()
	}

	pub fn duration_seconds(&self) -> f64 {
		if self.sample_rate == 0 {
			0.0
		} else {
			self.len() as f64 / f64::from(self.sample_rate)
		}
	}

	pub fn left(&self) -> &[f32] {
		&self.left
	}

	pub fn right(&self) -> &[f32] {
		&self.right
	}

	pub fn channels_mut(&mut self) -> (&mut Vec<f32>, &mut Vec<f32>) {
		(&mut self.left, &mut self.right)
	}

	#[inline]
	pub fn frame(&self, index: usize) -> (f32, f32) {
		(
			self.left.get(index).copied().unwrap_or(0.0),
			self.right.get(index).copied().unwrap_or(0.0),
		)
	}

	pub fn clamp_range(&self, range: Range<usize>) -> Range<usize> {
		let end = range.end.min(self.len());
		let start = range.start.min(end);

		start..end
	}

	pub fn slice(&self, range: Range<usize>) -> Self {
		let range = self.clamp_range(range);

		Self::from_channels(
			self.sample_rate,
			self.left[range.clone()].to_vec(),
			self.right[range].to_vec(),
		)
	}

	pub fn peak(&self, range: Range<usize>) -> f32 {
		let range = self.clamp_range(range);

		self.left[range.clone()]
			.iter()
			.chain(&self.right[range])
			.fold(0.0f32, |peak, sample| peak.max(sample.abs()))
	}

	pub fn interleaved(&self) -> Vec<f32> {
		self.left
			.iter()
			.zip(&self.right)
			.flat_map(|(&left, &right)| [left, right])
			.collect()
	}
}
