#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::process::ExitCode;

const DEFAULT_LOG_FILTER: &str = "info,wgpu_hal::vulkan::instance=off";

fn main() -> ExitCode {
	env_logger::Builder::from_env(env_logger::Env::default().default_filter_or(DEFAULT_LOG_FILTER)).init();

	match resona::app::run() {
		Ok(()) => ExitCode::SUCCESS,
		Err(error) => {
			log::error!("{error}");

			ExitCode::FAILURE
		}
	}
}
