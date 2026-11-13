use std::fs;
use std::io;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use directories::BaseDirs;

use crate::APP_NAME;
use crate::layout::Layout;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const DETACHED_PROCESS: u32 = 0x0000_0008;
const UNINSTALL_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\Resona";
const PUBLISHER: &str = "TheExeDEV";
const REMOVAL_DELAY_SECONDS: u32 = 3;

pub fn make_executable(_path: &Path) -> io::Result<()> {
	Ok(())
}

pub fn link_launcher(_binary: &Path, _link: &Path) -> io::Result<()> {
	Ok(())
}

pub fn is_running(binary: &Path) -> bool {
	let Some(name) = binary.file_name().and_then(|name| name.to_str()) else {
		return false;
	};

	hidden("tasklist")
		.args(["/FI", &format!("IMAGENAME eq {name}"), "/NH", "/FO", "CSV"])
		.output()
		.map(|output| {
			String::from_utf8_lossy(&output.stdout)
				.to_lowercase()
				.contains(&name.to_lowercase())
		})
		.unwrap_or(false)
}

pub fn register(layout: &Layout, version: &str) -> io::Result<()> {
	if let Some(shortcut) = start_menu_shortcut() {
		create_shortcut(&shortcut, &layout.binary, &layout.install_dir)?;
	}

	let uninstall = format!("\"{}\" --gui uninstall", layout.installer_copy.display());
	let install_dir = layout.install_dir.display().to_string();
	let icon = layout.binary.display().to_string();
	let display_version = version.trim_start_matches(['v', 'V']).to_owned();

	let values: [(&str, &str, String); 9] = [
		("DisplayName", "REG_SZ", APP_NAME.to_owned()),
		("DisplayVersion", "REG_SZ", display_version),
		("Publisher", "REG_SZ", PUBLISHER.to_owned()),
		("InstallLocation", "REG_SZ", install_dir),
		("DisplayIcon", "REG_SZ", icon),
		("UninstallString", "REG_SZ", uninstall),
		(
			"URLInfoAbout",
			"REG_SZ",
			format!("https://github.com/{}", crate::repository()),
		),
		("NoModify", "REG_DWORD", "1".to_owned()),
		("NoRepair", "REG_DWORD", "1".to_owned()),
	];

	for (name, kind, data) in values {
		let status = hidden("reg")
			.args(["add", UNINSTALL_KEY, "/v", name, "/t", kind, "/d", &data, "/f"])
			.stdout(Stdio::null())
			.stderr(Stdio::null())
			.status()?;

		if !status.success() {
			return Err(io::Error::other(format!("cannot write registry value {name}")));
		}
	}

	Ok(())
}

pub fn unregister(_layout: &Layout) -> io::Result<()> {
	if let Some(shortcut) = start_menu_shortcut() {
		match fs::remove_file(shortcut) {
			Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
			_ => {}
		}
	}

	let _ = hidden("reg")
		.args(["delete", UNINSTALL_KEY, "/f"])
		.stdout(Stdio::null())
		.stderr(Stdio::null())
		.status();

	Ok(())
}

pub fn remove_install_dir(layout: &Layout) -> io::Result<()> {
	let running_from_install_dir = std::env::current_exe()
		.ok()
		.and_then(|path| path.canonicalize().ok())
		.zip(layout.install_dir.canonicalize().ok())
		.is_some_and(|(exe, dir)| exe.starts_with(dir));

	if !running_from_install_dir {
		return match fs::remove_dir_all(&layout.install_dir) {
			Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
			_ => Ok(()),
		};
	}

	let script = format!(
		"ping -n {} 127.0.0.1 >nul & rmdir /s /q \"{}\"",
		REMOVAL_DELAY_SECONDS + 1,
		layout.install_dir.display()
	);

	Command::new("cmd")
		.args(["/C", &script])
		.creation_flags(CREATE_NO_WINDOW | DETACHED_PROCESS)
		.stdin(Stdio::null())
		.stdout(Stdio::null())
		.stderr(Stdio::null())
		.spawn()
		.map(drop)
}

pub fn launch(binary: &Path) -> io::Result<()> {
	Command::new(binary)
		.current_dir(binary.parent().unwrap_or(Path::new(".")))
		.creation_flags(DETACHED_PROCESS)
		.spawn()
		.map(drop)
}

fn start_menu_shortcut() -> Option<PathBuf> {
	BaseDirs::new().map(|base| {
		base.config_dir()
			.join(r"Microsoft\Windows\Start Menu\Programs")
			.join(format!("{APP_NAME}.lnk"))
	})
}

fn create_shortcut(shortcut: &Path, target: &Path, working_dir: &Path) -> io::Result<()> {
	if let Some(parent) = shortcut.parent() {
		fs::create_dir_all(parent)?;
	}

	let script = format!(
		"$s=(New-Object -ComObject WScript.Shell).CreateShortcut('{}');$s.TargetPath='{}';$s.WorkingDirectory='{}';$s.Description='Record, create and edit sound';$s.Save()",
		escape(shortcut),
		escape(target),
		escape(working_dir)
	);

	let status = hidden("powershell")
		.args([
			"-NoProfile",
			"-NonInteractive",
			"-ExecutionPolicy",
			"Bypass",
			"-Command",
			&script,
		])
		.stdout(Stdio::null())
		.stderr(Stdio::null())
		.status()?;

	if status.success() {
		Ok(())
	} else {
		Err(io::Error::other("cannot create the Start menu shortcut"))
	}
}

fn escape(path: &Path) -> String {
	path.display().to_string().replace('\'', "''")
}

fn hidden(program: &str) -> Command {
	let mut command = Command::new(program);
	command.creation_flags(CREATE_NO_WINDOW);
	command
}
