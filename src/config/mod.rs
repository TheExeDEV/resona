mod color;
mod paths;
mod settings;

pub use color::{ParseColorError, Rgb};
pub use paths::{APP_NAME, SETTINGS_FILE_NAME, settings_path};
pub use settings::{
	AudioSettings, BrowserSettings, ConfigError, DrumKitSettings, EditorSettings, EngineSettings,
	ExportSettings, GAIN_DB_RANGE, KeyboardSettings, MetronomeSettings, ProjectSettings, RecordingSettings,
	SamplerSettings, SequencerSettings, Settings, SynthSettings, ThemeSettings, UiSettings,
};
