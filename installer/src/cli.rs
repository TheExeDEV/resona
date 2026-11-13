use std::io::Write;
use std::process::ExitCode;

use crate::APP_NAME;
use crate::actions::{Installer, Outcome, Progress};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Command {
	Install { version: Option<String> },
	Update,
	Uninstall { purge: bool },
	Status,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Invocation {
	Window(Option<Command>),
	Command(Command),
	Help,
}

pub fn parse(arguments: impl IntoIterator<Item = String>) -> Result<Invocation, String> {
	let mut window = false;
	let mut command: Option<&str> = None;
	let mut version = None;
	let mut purge = false;
	let arguments: Vec<String> = arguments.into_iter().collect();
	let mut index = 0;

	while index < arguments.len() {
		match arguments[index].as_str() {
			"-h" | "--help" | "help" => return Ok(Invocation::Help),
			"--gui" => window = true,
			"--purge" => purge = true,
			"--version" => {
				index += 1;
				version = Some(
					arguments
						.get(index)
						.ok_or("--version needs a tag like v0.2.0")?
						.clone(),
				);
			}
			name @ ("install" | "update" | "uninstall" | "status") if command.is_none() => {
				command = Some(name)
			}
			other => return Err(format!("unknown argument '{other}'")),
		}

		index += 1;
	}

	let command = command.map(|name| match name {
		"install" => Command::Install { version },
		"update" => Command::Update,
		"uninstall" => Command::Uninstall { purge },
		_ => Command::Status,
	});

	Ok(match (window, command) {
		(true, command) => Invocation::Window(command),
		(false, Some(command)) => Invocation::Command(command),
		(false, None) => Invocation::Window(None),
	})
}

pub fn print_usage() {
	println!(
		"{APP_NAME} installer\n\n\
		usage: resona-installer [--gui] [command] [options]\n\n\
		Without arguments a window opens.\n\n\
		commands:\n  \
		install      install the latest release\n  \
		update       update to the latest release\n  \
		uninstall    remove {APP_NAME} from this device\n  \
		status       show the installed and the latest version\n\n\
		options:\n  \
		--version <tag>   install a specific release\n  \
		--purge           with uninstall, also delete settings\n  \
		--gui             run the command in a window\n\n\
		environment:\n  \
		GITHUB_TOKEN      token for private repositories (gh CLI is used if present)\n  \
		RESONA_REPOSITORY repository to install from"
	);
}

pub fn fail(message: &str) -> ExitCode {
	eprintln!("error: {message}");

	ExitCode::FAILURE
}

pub fn execute(command: Command) -> ExitCode {
	let installer = match Installer::new() {
		Ok(installer) => installer,
		Err(error) => return fail(&error.to_string()),
	};

	let mut progress = ConsoleProgress::default();

	let result = match command {
		Command::Install { version } => installer.install(version.as_deref(), &mut progress),
		Command::Update => installer.update(&mut progress),
		Command::Uninstall { purge } => installer.uninstall(purge, &mut progress),
		Command::Status => {
			let status = installer.status();

			println!("Platform:  {}", status.platform);
			println!("Installed: {}", status.installed.as_deref().unwrap_or("none"));
			println!(
				"Latest:    {}",
				status
					.latest
					.as_deref()
					.or(status.latest_error.as_deref())
					.unwrap_or("unknown")
			);

			if status.update_available() {
				println!("An update is available: run 'resona-installer update'");
			}

			return ExitCode::SUCCESS;
		}
	};

	progress.finish_line();

	match result {
		Ok(outcome) => {
			println!("{}", describe(&outcome));

			ExitCode::SUCCESS
		}
		Err(error) => fail(&error.to_string()),
	}
}

pub fn describe(outcome: &Outcome) -> String {
	match outcome {
		Outcome::Installed { version } => format!("{APP_NAME} {version} installed"),
		Outcome::Updated { from, to } => format!("{APP_NAME} updated from {from} to {to}"),
		Outcome::AlreadyLatest { version } => format!("{APP_NAME} {version} is already the latest version"),
		Outcome::Removed => format!("{APP_NAME} removed"),
	}
}

#[derive(Debug, Default)]
struct ConsoleProgress {
	last_percent: Option<u64>,
}

impl ConsoleProgress {
	fn finish_line(&mut self) {
		if self.last_percent.take().is_some() {
			println!();
		}
	}
}

impl Progress for ConsoleProgress {
	fn message(&mut self, text: &str) {
		self.finish_line();
		println!("{text}");
	}

	fn download(&mut self, received: u64, total: u64) {
		if total == 0 {
			return;
		}

		let percent = received * 100 / total;

		if self.last_percent != Some(percent) {
			self.last_percent = Some(percent);
			print!(
				"\r  {percent:>3}%  {:.1} / {:.1} MB",
				megabytes(received),
				megabytes(total)
			);
			let _ = std::io::stdout().flush();
		}
	}
}

fn megabytes(bytes: u64) -> f64 {
	bytes as f64 / (1024.0 * 1024.0)
}
