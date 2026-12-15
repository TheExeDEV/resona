use std::fs;
use std::path::PathBuf;

use directories::{ProjectDirs, UserDirs};

pub const APP_NAME: &str = "Resona";

pub const SETTINGS_FILE_NAME: &str = "settings.ini";
pub const PROJECTS_FOLDER_NAME: &str = "projects";
pub const RECOVERY_FOLDER_NAME: &str = "temp";
pub const PLUGINS_FOLDER_NAME: &str = "plugins";
pub const RECOVERY_SUFFIX: &str = "-rec";

const WORKSPACE_FOLDER_NAME: &str = "Resona Projects";
const LEGACY_SETTINGS_FILE_NAME: &str = "settings.toml";
const QUALIFIER: &str = "dev";
const ORGANIZATION: &str = "";

pub fn workspace_dir() -> PathBuf {
	UserDirs::new()
		.and_then(|dirs| {
			dirs.document_dir()
				.map(|documents| documents.join(WORKSPACE_FOLDER_NAME))
		})
		.unwrap_or_else(|| std::env::temp_dir().join(WORKSPACE_FOLDER_NAME))
}

pub fn default_projects_dir() -> PathBuf {
	workspace_dir().join(PROJECTS_FOLDER_NAME)
}

pub fn plugins_dir() -> PathBuf {
	workspace_dir().join(PLUGINS_FOLDER_NAME)
}

pub fn recovery_dir() -> PathBuf {
	workspace_dir().join(RECOVERY_FOLDER_NAME)
}

pub fn settings_path() -> Option<PathBuf> {
	let path = workspace_dir().join(SETTINGS_FILE_NAME);

	if !path.exists()
		&& let Some(legacy) = legacy_settings_path().filter(|legacy| legacy.exists())
	{
		let copied = fs::create_dir_all(workspace_dir()).and_then(|()| fs::copy(&legacy, &path));

		match copied {
			Ok(_) => log::info!("moved settings from {} to {}", legacy.display(), path.display()),
			Err(error) => log::warn!("could not move settings from {}: {error}", legacy.display()),
		}
	}

	Some(path)
}

fn legacy_settings_path() -> Option<PathBuf> {
	ProjectDirs::from(QUALIFIER, ORGANIZATION, APP_NAME)
		.map(|dirs| dirs.config_dir().join(LEGACY_SETTINGS_FILE_NAME))
}
