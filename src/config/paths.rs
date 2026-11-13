use std::path::PathBuf;

use directories::ProjectDirs;

pub const APP_NAME: &str = "Resona";

pub const SETTINGS_FILE_NAME: &str = "settings.toml";

const QUALIFIER: &str = "dev";
const ORGANIZATION: &str = "";

pub fn settings_path() -> Option<PathBuf> {
	ProjectDirs::from(QUALIFIER, ORGANIZATION, APP_NAME)
		.map(|dirs| dirs.config_dir().join(SETTINGS_FILE_NAME))
}
