mod clap;
mod scan;
#[cfg(windows)]
mod window;

use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use thiserror::Error;

pub use clap::{PluginInstance, PluginProcessor, poll_main_thread};
pub use scan::{default_folders, scan_folders};

pub const MAX_PROCESS_FRAMES: usize = 8192;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PluginFormat {
	Clap,
	Vst3,
}

impl PluginFormat {
	pub const ALL: [Self; 2] = [Self::Clap, Self::Vst3];

	pub const fn label(self) -> &'static str {
		match self {
			Self::Clap => "CLAP",
			Self::Vst3 => "VST3",
		}
	}

	pub const fn is_hosted(self) -> bool {
		matches!(self, Self::Clap)
	}
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PluginRole {
	Instrument,
	Effect,
	Other,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PluginReference {
	pub format: PluginFormat,
	pub path: PathBuf,
	pub id: String,
	pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PluginInfo {
	pub reference: PluginReference,
	pub vendor: String,
	pub version: String,
	pub role: PluginRole,
}

#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum PluginError {
	#[error("cannot load {0}: {1}")]
	Load(PathBuf, String),

	#[error("{0} is not a CLAP plugin")]
	NotClap(PathBuf),

	#[error("{0} uses an unsupported CLAP version")]
	Version(PathBuf),

	#[error("{0} refused to start")]
	Init(PathBuf),

	#[error("{0} has no plugin factory")]
	NoFactory(PathBuf),

	#[error("plugin '{0}' was not found in its file")]
	NotFound(String),

	#[error("plugin '{0}' could not be created")]
	Create(String),

	#[error("plugin '{0}' could not be activated")]
	Activate(String),

	#[error("{0} plugins cannot be loaded yet")]
	Unsupported(&'static str),
}
