use std::sync::Arc;

use rtrb::{Consumer, Producer};

use super::{EngineCommand, Garbage, Telemetry};

#[derive(Debug)]
pub struct EngineHandle {
	commands: Producer<EngineCommand>,
	garbage: Consumer<Garbage>,
	telemetry: Arc<Telemetry>,
	sample_rate: f32,
	max_channels: usize,
	steps_per_beat: u32,
}

impl EngineHandle {
	pub(super) fn new(
		commands: Producer<EngineCommand>,
		garbage: Consumer<Garbage>,
		telemetry: Arc<Telemetry>,
		sample_rate: f32,
		max_channels: usize,
		steps_per_beat: u32,
	) -> Self {
		Self {
			commands,
			garbage,
			telemetry,
			sample_rate,
			max_channels,
			steps_per_beat,
		}
	}

	pub fn send(&mut self, command: EngineCommand) -> bool {
		match self.commands.push(command) {
			Ok(()) => true,
			Err(rtrb::PushError::Full(command)) => {
				log::warn!("engine command queue is full, dropped {command:?}");

				false
			}
		}
	}

	pub fn collect_garbage(&mut self) -> usize {
		let mut collected = 0;

		while self.garbage.pop().is_ok() {
			collected += 1;
		}

		collected
	}

	pub fn telemetry(&self) -> &Telemetry {
		&self.telemetry
	}

	pub fn sample_rate(&self) -> f32 {
		self.sample_rate
	}

	pub fn max_channels(&self) -> usize {
		self.max_channels
	}

	pub fn steps_per_beat(&self) -> u32 {
		self.steps_per_beat
	}
}
