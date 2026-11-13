const DEFAULT_SEED: u32 = 0x9E37_79B9;

#[derive(Clone, Copy, Debug)]
pub struct Noise {
	state: u32,
}

impl Noise {
	pub fn new(seed: u32) -> Self {
		Self { state: seed.max(1) }
	}

	#[inline]
	pub fn tick(&mut self) -> f32 {
		let mut state = self.state;
		state ^= state << 13;
		state ^= state >> 17;
		state ^= state << 5;
		self.state = state;

		state as f32 / u32::MAX as f32 * 2.0 - 1.0
	}
}

impl Default for Noise {
	fn default() -> Self {
		Self::new(DEFAULT_SEED)
	}
}
