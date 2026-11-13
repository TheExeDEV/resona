#[derive(Clone, Debug)]
pub struct DelayLine {
	buffer: Box<[f32]>,
	write: usize,
}

impl DelayLine {
	pub fn new(max_delay_samples: usize) -> Self {
		Self {
			buffer: vec![0.0; max_delay_samples.max(1) + 2].into_boxed_slice(),
			write: 0,
		}
	}

	pub fn capacity(&self) -> usize {
		self.buffer.len() - 2
	}

	pub fn clear(&mut self) {
		self.buffer.fill(0.0);
	}

	#[inline]
	pub fn read(&self, delay_samples: f32) -> f32 {
		let length = self.buffer.len();
		let delay = delay_samples.clamp(1.0, self.capacity() as f32);
		let whole = delay.floor() as usize;
		let fraction = delay - whole as f32;
		let newer = (self.write + length - whole) % length;
		let older = (newer + length - 1) % length;

		self.buffer[newer] + (self.buffer[older] - self.buffer[newer]) * fraction
	}

	#[inline]
	pub fn write(&mut self, sample: f32) {
		self.buffer[self.write] = sample;
		self.write = (self.write + 1) % self.buffer.len();
	}
}
