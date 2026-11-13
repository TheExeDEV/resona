use std::sync::Arc;

use rtrb::Producer;

use super::{EngineCommand, Telemetry};

#[derive(Debug)]
pub struct EngineHandle {
	commands: Producer<EngineCommand>,
	telemetry: Arc<Telemetry>,
	sample_rate: f32,
}

impl EngineHandle {
	pub(super) fn new(
		commands: Producer<EngineCommand>,
		telemetry: Arc<Telemetry>,
		sample_rate: f32,
	) -> Self {
		Self {
			commands,
			telemetry,
			sample_rate,
		}
	}

	pub fn send(&mut self, command: EngineCommand) -> bool {
		match self.commands.push(command) {
			Ok(()) => true,
			Err(_) => {
				log::warn!("engine command queue is full, dropped {command:?}");

				false
			}
		}
	}

	pub fn telemetry(&self) -> &Telemetry {
		&self.telemetry
	}

	pub fn sample_rate(&self) -> f32 {
		self.sample_rate
	}
}
