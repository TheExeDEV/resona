use std::fs;
use std::io;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::Path;
use std::process::{Command, Stdio};

use crate::layout::Layout;

const EXECUTABLE_MODE: u32 = 0o755;

pub fn make_executable(path: &Path) -> io::Result<()> {
	fs::set_permissions(path, fs::Permissions::from_mode(EXECUTABLE_MODE))
}

pub fn link_launcher(binary: &Path, link: &Path) -> io::Result<()> {
	if let Some(parent) = link.parent() {
		fs::create_dir_all(parent)?;
	}

	match fs::symlink_metadata(link) {
		Ok(metadata) if metadata.file_type().is_symlink() => fs::remove_file(link)?,
		Ok(_) => return Ok(()),
		Err(_) => {}
	}

	symlink(binary, link)
}

pub fn is_running(binary: &Path) -> bool {
	let Some(name) = binary.file_name().and_then(|name| name.to_str()) else {
		return false;
	};

	Command::new("pgrep")
		.args(["-x", name])
		.stdout(Stdio::null())
		.stderr(Stdio::null())
		.status()
		.is_ok_and(|status| status.success())
}

pub fn remove_install_dir(layout: &Layout) -> io::Result<()> {
	match fs::remove_dir_all(&layout.install_dir) {
		Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
		_ => Ok(()),
	}
}

pub fn launch(binary: &Path) -> io::Result<()> {
	Command::new(binary)
		.stdin(Stdio::null())
		.stdout(Stdio::null())
		.stderr(Stdio::null())
		.spawn()
		.map(drop)
}
