use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Note {
	pub start: u32,
	pub length: u32,
	pub key: u8,
	pub velocity: f32,
}

impl Note {
	pub fn end(&self) -> u32 {
		self.start + self.length.max(1)
	}

	pub fn covers(&self, step: u32) -> bool {
		(self.start..self.end()).contains(&step)
	}
}
