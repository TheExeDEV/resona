#[derive(Clone, Copy, Debug)]
pub struct SmoothedValue {
	current: f32,
	target: f32,
	step: f32,
	remaining: u32,
	ramp_samples: u32,
}

impl SmoothedValue {
	pub fn new(initial: f32, ramp_samples: u32) -> Self {
		Self {
			current: initial,
			target: initial,
			step: 0.0,
			remaining: 0,
			ramp_samples,
		}
	}

	pub fn ramp_samples_for(milliseconds: f32, sample_rate: f32) -> u32 {
		(milliseconds.max(0.0) * 0.001 * sample_rate).round() as u32
	}

	pub fn set_target(&mut self, target: f32) {
		if target == self.target {
			return;
		}

		self.target = target;

		if self.ramp_samples == 0 {
			self.current = target;
			self.remaining = 0;

			return;
		}

		self.remaining = self.ramp_samples;
		self.step = (target - self.current) / self.ramp_samples as f32;
	}

	pub fn set_immediate(&mut self, value: f32) {
		self.current = value;
		self.target = value;
		self.remaining = 0;
	}

	pub fn current(&self) -> f32 {
		self.current
	}

	pub fn target(&self) -> f32 {
		self.target
	}

	pub fn is_smoothing(&self) -> bool {
		self.remaining > 0
	}

	#[inline]
	pub fn tick(&mut self) -> f32 {
		if self.remaining > 0 {
			self.remaining -= 1;
			self.current = if self.remaining == 0 {
				self.target
			} else {
				self.current + self.step
			};
		}

		self.current
	}
}
