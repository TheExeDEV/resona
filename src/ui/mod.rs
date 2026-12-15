pub mod actions;
pub mod browser;
pub mod channel_rack;
pub mod eq_graph;
pub mod fonts;
pub mod gpu;
pub mod icons;
pub mod inspector;
pub mod keymap;
pub mod knob;
pub mod level_meter;
pub mod menu_bar;
pub mod meters;
pub mod mixer;
pub mod motion;
pub mod piano_roll;
pub mod playlist;
pub mod sound_editor;
pub mod spectrum;
pub mod start_screen;
pub mod status_bar;
pub mod surface;
pub mod tabs;
pub mod theme;
pub mod toolbar;
pub mod widgets;

pub use actions::{CenterTab, UiAction, Window};
pub use keymap::Keymap;
pub use knob::Knob;
pub use level_meter::LevelMeter;
pub use meters::Meters;
pub use sound_editor::SoundEditor;
pub use spectrum::Spectrum;
pub use surface::Backdrop;
pub use theme::Theme;
pub use toolbar::TransportStatus;

use crate::config::Settings;
use crate::engine::EngineCommand;
use crate::project::Project;

#[derive(Debug)]
pub struct Studio<'a> {
	pub settings: &'a mut Settings,
	pub project: &'a mut Project,
	pub meters: &'a mut Meters,
	pub spectrum: &'a Spectrum,
	pub theme: &'a Theme,
	pub status: &'a TransportStatus,
	pub commands: &'a mut Vec<EngineCommand>,
	pub actions: &'a mut Vec<UiAction>,
}
