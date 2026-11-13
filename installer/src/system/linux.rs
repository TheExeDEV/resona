use std::fs;
use std::io;
use std::path::PathBuf;
use std::process::{Command, Stdio};

use directories::BaseDirs;

use crate::APP_NAME;
use crate::layout::Layout;

const DESKTOP_FILE_NAME: &str = "resona.desktop";

fn applications_dir() -> Option<PathBuf> {
	BaseDirs::new().map(|base| base.data_local_dir().join("applications"))
}

pub fn register(layout: &Layout, _version: &str) -> io::Result<()> {
	let Some(directory) = applications_dir() else {
		return Ok(());
	};

	fs::create_dir_all(&directory)?;

	let entry = format!(
		"[Desktop Entry]\n\
		Type=Application\n\
		Name={APP_NAME}\n\
		GenericName=Digital Audio Workstation\n\
		Comment=Record, create and edit sound\n\
		Exec=\"{}\"\n\
		Icon=audio-x-generic\n\
		Terminal=false\n\
		Categories=AudioVideo;Audio;Music;Recorder;Sequencer;\n\
		StartupWMClass=resona\n",
		layout.binary.display()
	);

	fs::write(directory.join(DESKTOP_FILE_NAME), entry)?;
	refresh_desktop_database(&directory);

	Ok(())
}

pub fn unregister(_layout: &Layout) -> io::Result<()> {
	let Some(directory) = applications_dir() else {
		return Ok(());
	};

	match fs::remove_file(directory.join(DESKTOP_FILE_NAME)) {
		Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
		_ => {}
	}

	refresh_desktop_database(&directory);

	Ok(())
}

fn refresh_desktop_database(directory: &std::path::Path) {
	let _ = Command::new("update-desktop-database")
		.arg(directory)
		.stdout(Stdio::null())
		.stderr(Stdio::null())
		.status();
}
