#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::process::ExitCode;

use resona_installer::cli::{self, Invocation};

fn main() -> ExitCode {
	match cli::parse(std::env::args().skip(1)) {
		Ok(Invocation::Window(start)) => match resona_installer::ui::run_with(start) {
			Ok(()) => ExitCode::SUCCESS,
			Err(error) => cli::fail(&error.to_string()),
		},
		Ok(Invocation::Command(command)) => cli::execute(command),
		Ok(Invocation::Help) => {
			cli::print_usage();

			ExitCode::SUCCESS
		}
		Err(error) => {
			cli::print_usage();

			cli::fail(&error)
		}
	}
}
