mod appearance;
mod color;
mod paths;
mod presets;
mod settings;

pub use appearance::{APPEARANCE_REVISION, AppearanceSettings, BackdropStyle, GpuBackend};
pub use color::{ParseColorError, Rgb};
pub use paths::{
	APP_NAME, PLUGINS_FOLDER_NAME, PROJECTS_FOLDER_NAME, RECOVERY_FOLDER_NAME, RECOVERY_SUFFIX,
	SETTINGS_FILE_NAME, default_projects_dir, plugins_dir, recovery_dir, settings_path, workspace_dir,
};
pub use presets::ThemePreset;
pub use settings::{
	AudioSettings, BrowserSettings, ConfigError, DrumKitSettings, EditorSettings, EngineSettings,
	ExportSettings, GAIN_DB_RANGE, KeyboardSettings, MetronomeSettings, ProjectSettings, RecordingSettings,
	SamplerSettings, SequencerSettings, Settings, SynthSettings, THEME_REVISION, ThemeSettings, UiSettings,
};
