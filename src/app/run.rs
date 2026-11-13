use eframe::egui;
use thiserror::Error;

use super::{AudioSession, ResonaApp};
use crate::config::{APP_NAME, Settings, settings_path};

const MIN_WINDOW_SIZE: [f32; 2] = [720.0, 420.0];

#[derive(Debug, Error)]
pub enum AppError {
	#[error("cannot start the interface: {0}")]
	Interface(#[from] eframe::Error),
}

pub fn run() -> Result<(), AppError> {
	let settings_path = settings_path();
	let settings = settings_path
		.as_deref()
		.map(Settings::load_or_create)
		.unwrap_or_default();

	if let Some(path) = &settings_path {
		log::info!("settings: {}", path.display());
	}

	let audio = AudioSession::start(&settings).map_err(|error| {
		log::error!("{error}");

		error.to_string()
	});

	let options = eframe::NativeOptions {
		viewport: egui::ViewportBuilder::default()
			.with_title(APP_NAME)
			.with_inner_size([settings.ui.window_width, settings.ui.window_height])
			.with_maximized(settings.ui.start_maximized)
			.with_min_inner_size(MIN_WINDOW_SIZE),
		..Default::default()
	};

	eframe::run_native(
		APP_NAME,
		options,
		Box::new(move |creation| Ok(Box::new(ResonaApp::new(creation, settings, settings_path, audio)))),
	)?;

	Ok(())
}
