mod color;
mod paths;
mod settings;

pub use color::{ParseColorError, Rgb};
pub use paths::{APP_NAME, SETTINGS_FILE_NAME, settings_path};
pub use settings::{
	AudioSettings, ConfigError, EngineSettings, GAIN_DB_RANGE, KeyboardSettings, MetronomeSettings, Settings,
	SynthSettings, ThemeSettings, UiSettings,
};
