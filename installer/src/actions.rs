use std::fs;
use std::io;
use std::path::Path;

use thiserror::Error;

use crate::github::{GitHubClient, GitHubError, Release};
use crate::layout::{Layout, NoHomeDirectory};
use crate::platform::Platform;
use crate::version::is_newer;
use crate::{APP_NAME, system};

const DOWNLOAD_SUFFIX: &str = "download";

#[derive(Debug, Error)]
pub enum ActionError {
	#[error("this system is not supported")]
	UnsupportedPlatform,

	#[error(transparent)]
	NoHome(#[from] NoHomeDirectory),

	#[error(transparent)]
	GitHub(#[from] GitHubError),

	#[error("release {tag} has no build for {platform}")]
	MissingAsset { tag: String, platform: Platform },

	#[error("{APP_NAME} is not installed")]
	NotInstalled,

	#[error("{APP_NAME} is running; close it and try again")]
	AppRunning,

	#[error("file system error: {0}")]
	Io(#[from] io::Error),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
	Installed { version: String },
	Updated { from: String, to: String },
	AlreadyLatest { version: String },
	Removed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Status {
	pub platform: Platform,
	pub installed: Option<String>,
	pub latest: Option<String>,
	pub latest_error: Option<String>,
}

impl Status {
	pub fn update_available(&self) -> bool {
		match (&self.installed, &self.latest) {
			(Some(installed), Some(latest)) => is_newer(latest, installed),
			_ => false,
		}
	}
}

pub trait Progress {
	fn message(&mut self, text: &str);
	fn download(&mut self, received: u64, total: u64);
}

#[derive(Debug)]
pub struct Installer {
	platform: Platform,
	layout: Layout,
	client: GitHubClient,
}

impl Installer {
	pub fn new() -> Result<Self, ActionError> {
		let platform = Platform::current().ok_or(ActionError::UnsupportedPlatform)?;

		Ok(Self {
			platform,
			layout: Layout::for_platform(platform)?,
			client: GitHubClient::new(crate::repository()),
		})
	}

	pub fn platform(&self) -> Platform {
		self.platform
	}

	pub fn layout(&self) -> &Layout {
		&self.layout
	}

	pub fn status(&self) -> Status {
		let latest = self.client.release(None);

		Status {
			platform: self.platform,
			installed: self.layout.installed_version(),
			latest_error: latest.as_ref().err().map(ToString::to_string),
			latest: latest.ok().map(|release| release.tag_name),
		}
	}

	pub fn install(&self, tag: Option<&str>, progress: &mut dyn Progress) -> Result<Outcome, ActionError> {
		progress.message("Checking the latest release");

		let release = self.client.release(tag)?;
		let installed = self.layout.installed_version();

		if installed.as_deref() == Some(release.tag_name.as_str()) && self.layout.is_installed() {
			return Ok(Outcome::AlreadyLatest {
				version: release.tag_name,
			});
		}

		self.install_release(&release, progress)?;

		Ok(match installed {
			Some(from) => Outcome::Updated {
				from,
				to: release.tag_name,
			},
			None => Outcome::Installed {
				version: release.tag_name,
			},
		})
	}

	pub fn update(&self, progress: &mut dyn Progress) -> Result<Outcome, ActionError> {
		if !self.layout.is_installed() {
			return Err(ActionError::NotInstalled);
		}

		self.install(None, progress)
	}

	pub fn uninstall(
		&self,
		remove_settings: bool,
		progress: &mut dyn Progress,
	) -> Result<Outcome, ActionError> {
		if !self.layout.is_installed() && !self.layout.install_dir.exists() {
			return Err(ActionError::NotInstalled);
		}

		ensure_not_running(&self.layout)?;
		progress.message("Removing shortcuts");
		system::unregister(&self.layout)?;

		if let Some(link) = &self.layout.launcher_link {
			remove_file_if_exists(link)?;
		}

		if remove_settings {
			progress.message("Removing settings");

			for directory in &self.layout.settings_dirs {
				remove_dir_if_exists(directory)?;
			}
		}

		progress.message("Removing files");
		system::remove_install_dir(&self.layout)?;

		Ok(Outcome::Removed)
	}

	fn install_release(&self, release: &Release, progress: &mut dyn Progress) -> Result<(), ActionError> {
		let asset_name = self.platform.app_asset_name();
		let asset = release
			.asset(&asset_name)
			.ok_or_else(|| ActionError::MissingAsset {
				tag: release.tag_name.clone(),
				platform: self.platform,
			})?;

		ensure_not_running(&self.layout)?;

		let binary_dir = self.layout.binary.parent().unwrap_or(&self.layout.install_dir);
		fs::create_dir_all(binary_dir)?;

		let download = self.layout.binary.with_extension(DOWNLOAD_SUFFIX);
		progress.message(&format!("Downloading {APP_NAME} {}", release.tag_name));

		let result = self.client.download(asset, &download, |received, total| {
			progress.download(received, total);
		});

		if let Err(error) = result {
			let _ = fs::remove_file(&download);

			return Err(error.into());
		}

		progress.message("Installing");
		system::make_executable(&download)?;
		fs::rename(&download, &self.layout.binary).map_err(|error| match error.kind() {
			io::ErrorKind::PermissionDenied => ActionError::AppRunning,
			_ => ActionError::Io(error),
		})?;
		fs::write(&self.layout.version_file, &release.tag_name)?;

		self.copy_installer();
		system::register(&self.layout, &release.tag_name)?;

		if let Some(link) = &self.layout.launcher_link {
			system::link_launcher(&self.layout.binary, link)?;
		}

		Ok(())
	}

	fn copy_installer(&self) {
		let Ok(current) = std::env::current_exe() else {
			return;
		};

		if paths_match(&current, &self.layout.installer_copy) {
			return;
		}

		if let Some(parent) = self.layout.installer_copy.parent() {
			let _ = fs::create_dir_all(parent);
		}

		if let Err(error) = fs::copy(&current, &self.layout.installer_copy) {
			log::warn!("could not keep a copy of the installer: {error}");
		}
	}
}

fn ensure_not_running(layout: &Layout) -> Result<(), ActionError> {
	if system::is_running(&layout.binary) {
		return Err(ActionError::AppRunning);
	}

	Ok(())
}

fn paths_match(left: &Path, right: &Path) -> bool {
	match (left.canonicalize(), right.canonicalize()) {
		(Ok(left), Ok(right)) => left == right,
		_ => left == right,
	}
}

fn remove_file_if_exists(path: &Path) -> io::Result<()> {
	match fs::remove_file(path) {
		Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
		_ => Ok(()),
	}
}

fn remove_dir_if_exists(path: &Path) -> io::Result<()> {
	match fs::remove_dir_all(path) {
		Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
		_ => Ok(()),
	}
}
