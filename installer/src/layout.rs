use std::path::PathBuf;

use directories::{BaseDirs, ProjectDirs};
use thiserror::Error;

use crate::APP_NAME;
use crate::platform::{Os, Platform};

const SETTINGS_QUALIFIER: &str = "dev";
const SETTINGS_ORGANIZATION: &str = "";
const BINARY_NAME: &str = "resona";
const INSTALLER_NAME: &str = "resona-installer";
const VERSION_FILE_NAME: &str = "version";

#[derive(Debug, Error)]
#[error("cannot find the home directory")]
pub struct NoHomeDirectory;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Layout {
	pub os: Os,
	pub install_dir: PathBuf,
	pub binary: PathBuf,
	pub installer_copy: PathBuf,
	pub version_file: PathBuf,
	pub launcher_link: Option<PathBuf>,
	pub settings_dirs: Vec<PathBuf>,
}

impl Layout {
	pub fn for_platform(platform: Platform) -> Result<Self, NoHomeDirectory> {
		let base = BaseDirs::new().ok_or(NoHomeDirectory)?;
		let home = base.home_dir();
		let extension = platform.os.executable_extension();

		let settings_dirs = ProjectDirs::from(SETTINGS_QUALIFIER, SETTINGS_ORGANIZATION, APP_NAME)
			.map(|dirs| {
				let mut paths = vec![dirs.config_dir().to_path_buf(), dirs.data_dir().to_path_buf()];
				paths.dedup();
				paths
			})
			.unwrap_or_default();

		let layout = match platform.os {
			Os::Windows => {
				let install_dir = base.data_local_dir().join("Programs").join(APP_NAME);

				Self {
					os: platform.os,
					binary: install_dir.join(format!("{BINARY_NAME}{extension}")),
					installer_copy: install_dir.join(format!("{INSTALLER_NAME}{extension}")),
					version_file: install_dir.join(VERSION_FILE_NAME),
					launcher_link: None,
					install_dir,
					settings_dirs,
				}
			}
			Os::MacOs => {
				let install_dir = home.join("Applications").join(format!("{APP_NAME}.app"));
				let contents = install_dir.join("Contents");

				Self {
					os: platform.os,
					binary: contents.join("MacOS").join(BINARY_NAME),
					installer_copy: contents.join("Resources").join(INSTALLER_NAME),
					version_file: contents.join("Resources").join(VERSION_FILE_NAME),
					launcher_link: Some(home.join(".local").join("bin").join(BINARY_NAME)),
					install_dir,
					settings_dirs,
				}
			}
			Os::Linux => {
				let share = base.data_local_dir().to_path_buf();
				let install_dir = share.join(BINARY_NAME);

				Self {
					os: platform.os,
					binary: install_dir.join(BINARY_NAME),
					installer_copy: install_dir.join(INSTALLER_NAME),
					version_file: install_dir.join(VERSION_FILE_NAME),
					launcher_link: Some(home.join(".local").join("bin").join(BINARY_NAME)),
					install_dir,
					settings_dirs,
				}
			}
		};

		Ok(layout)
	}

	pub fn installed_version(&self) -> Option<String> {
		std::fs::read_to_string(&self.version_file)
			.ok()
			.map(|text| text.trim().to_owned())
			.filter(|text| !text.is_empty())
	}

	pub fn is_installed(&self) -> bool {
		self.binary.exists()
	}
}
