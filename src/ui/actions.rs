use std::path::PathBuf;
use std::sync::Arc;

use crate::config::ThemePreset;
use crate::plugins::PluginReference;
use crate::sound::AudioClip;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CenterTab {
	#[default]
	Playlist,
	ChannelRack,
	PianoRoll,
	SoundEditor,
}

impl CenterTab {
	pub const ALL: [Self; 4] = [
		Self::Playlist,
		Self::ChannelRack,
		Self::PianoRoll,
		Self::SoundEditor,
	];

	pub const fn label(self) -> &'static str {
		match self {
			Self::Playlist => "Playlist",
			Self::ChannelRack => "Channel rack",
			Self::PianoRoll => "Piano roll",
			Self::SoundEditor => "Sound editor",
		}
	}

	pub const fn shortcut(self) -> &'static str {
		match self {
			Self::Playlist => "F5",
			Self::ChannelRack => "F6",
			Self::PianoRoll => "F7",
			Self::SoundEditor => "F8",
		}
	}
}

#[derive(Clone, Debug)]
pub enum UiAction {
	ShowStartScreen,
	OpenProject,
	OpenRecent(PathBuf),
	SaveProject,
	SaveProjectAs,
	ImportAudio,
	ExportProject,
	SaveSettings,
	Quit,
	ToggleRecording,
	LoadSampleFile(PathBuf),
	EditFile(PathBuf),
	EditClip { clip: Arc<AudioClip>, name: String },
	SendEditorToRack,
	OpenEditorFile,
	SaveEditorFile,
	PreviewEditor { start: usize, end: usize },
	StopPreview,
	SelectPattern(usize),
	ShowTab(CenterTab),
	ShowWindow(Window),
	RefreshBrowser,
	ScanPlugins,
	AddPlugin(PluginReference),
	Notify(String),
	ApplyPreset(ThemePreset),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Window {
	Settings,
	Shortcuts,
	About,
	Export,
}
