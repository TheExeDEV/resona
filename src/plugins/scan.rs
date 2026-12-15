use std::fs;
use std::path::{Path, PathBuf};

use super::{PluginFormat, PluginInfo, PluginReference, PluginRole, clap};
use crate::config::plugins_dir;

const MAX_DEPTH: usize = 4;

pub fn default_folders(format: PluginFormat) -> Vec<PathBuf> {
	let folder = match format {
		PluginFormat::Clap => "CLAP",
		PluginFormat::Vst3 => "VST3",
	};
	let mut folders = vec![plugins_dir()];

	if cfg!(target_os = "windows") {
		folders
			.extend(std::env::var_os("COMMONPROGRAMFILES").map(|common| PathBuf::from(common).join(folder)));
		folders.extend(
			std::env::var_os("LOCALAPPDATA")
				.map(|local| PathBuf::from(local).join("Programs").join("Common").join(folder)),
		);
	} else if cfg!(target_vendor = "apple") {
		folders.push(PathBuf::from("/Library/Audio/Plug-Ins").join(folder));
		folders.extend(
			std::env::var_os("HOME")
				.map(|home| PathBuf::from(home).join("Library/Audio/Plug-Ins").join(folder)),
		);
	} else {
		let hidden = format!(".{}", folder.to_lowercase());

		folders.extend(std::env::var_os("HOME").map(|home| PathBuf::from(home).join(hidden)));
		folders.push(PathBuf::from("/usr/lib").join(folder.to_lowercase()));
		folders.push(PathBuf::from("/usr/local/lib").join(folder.to_lowercase()));
	}

	folders
}

pub fn scan_folders(format: PluginFormat, folders: &[PathBuf]) -> (Vec<PluginInfo>, Vec<String>) {
	let mut files = Vec::new();

	for folder in folders {
		collect(format, folder, 0, &mut files);
	}

	files.sort();
	files.dedup();

	let mut plugins = Vec::new();
	let mut problems = Vec::new();

	for file in files {
		match format {
			PluginFormat::Clap => match clap::describe(&file) {
				Ok(found) => plugins.extend(found),
				Err(error) => problems.push(error.to_string()),
			},
			PluginFormat::Vst3 => plugins.push(vst3_entry(&file)),
		}
	}

	(plugins, problems)
}

fn collect(format: PluginFormat, folder: &Path, depth: usize, files: &mut Vec<PathBuf>) {
	let Ok(entries) = fs::read_dir(folder) else {
		return;
	};

	for entry in entries.flatten() {
		let path = entry.path();

		if is_plugin(format, &path) {
			files.push(path);
		} else if depth < MAX_DEPTH && path.is_dir() {
			collect(format, &path, depth + 1, files);
		}
	}
}

fn is_plugin(format: PluginFormat, path: &Path) -> bool {
	let extension = match format {
		PluginFormat::Clap => "clap",
		PluginFormat::Vst3 => "vst3",
	};

	path.extension()
		.is_some_and(|found| found.eq_ignore_ascii_case(extension))
}

fn vst3_entry(path: &Path) -> PluginInfo {
	let name = path
		.file_stem()
		.map(|stem| stem.to_string_lossy().into_owned())
		.unwrap_or_default();

	PluginInfo {
		reference: PluginReference {
			format: PluginFormat::Vst3,
			path: path.to_owned(),
			id: name.clone(),
			name,
		},
		vendor: String::new(),
		version: String::new(),
		role: PluginRole::Other,
	}
}
