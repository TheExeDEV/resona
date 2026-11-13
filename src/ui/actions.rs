use std::path::PathBuf;
use std::sync::Arc;

use crate::sound::AudioClip;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CenterTab {
	#[default]
	ChannelRack,
	PianoRoll,
	SoundEditor,
}

impl CenterTab {
	pub const ALL: [Self; 3] = [Self::ChannelRack, Self::PianoRoll, Self::SoundEditor];

	pub const fn label(self) -> &'static str {
		match self {
			Self::ChannelRack => "Channel rack",
			Self::PianoRoll => "Piano roll",
			Self::SoundEditor => "Sound editor",
		}
	}
}

#[derive(Clone, Debug)]
pub enum UiAction {
	NewProject,
	ImportAudio,
	ExportPattern,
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
	ShowTab(CenterTab),
	ShowWindow(Window),
	RefreshBrowser,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Window {
	AudioDevices,
	Shortcuts,
	About,
	Export,
}
