use crate::audio::{AudioError, AudioOutput};
use crate::config::Settings;
use crate::engine::{self, EngineConfig, EngineHandle};

#[derive(Debug)]
pub struct AudioSession {
	pub handle: EngineHandle,
	pub output: AudioOutput,
}

impl AudioSession {
	pub fn start(settings: &Settings) -> Result<Self, AudioError> {
		let (output, handle) = AudioOutput::open(&settings.audio, |format| {
			engine::create(EngineConfig::from_settings(settings, format))
		})?;

		Ok(Self { handle, output })
	}
}
