use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;

use eframe::egui::{self, Align, Button, Color32, Grid, Layout, ProgressBar, RichText, Ui};

use crate::actions::{Installer, Outcome, Progress, Status};
use crate::cli::{Command, describe};
use crate::{APP_NAME, system};

const WINDOW_SIZE: [f32; 2] = [480.0, 340.0];
const ACCENT: Color32 = Color32::from_rgb(0xFF, 0x9F, 0x1C);
const BUTTON_HEIGHT: f32 = 32.0;

pub fn run() -> Result<(), eframe::Error> {
	run_with(None)
}

pub fn run_with(start: Option<Command>) -> Result<(), eframe::Error> {
	let options = eframe::NativeOptions {
		viewport: egui::ViewportBuilder::default()
			.with_title(format!("{APP_NAME} Installer"))
			.with_inner_size(WINDOW_SIZE)
			.with_resizable(false),
		..Default::default()
	};

	eframe::run_native(
		&format!("{APP_NAME} Installer"),
		options,
		Box::new(move |creation| Ok(Box::new(InstallerApp::new(&creation.egui_ctx, start)))),
	)
}

#[derive(Debug)]
enum Event {
	Status(Status),
	Message(String),
	Download { received: u64, total: u64 },
	Finished(Result<Outcome, String>),
}

#[derive(Debug)]
struct ChannelProgress {
	sender: Sender<Event>,
	context: egui::Context,
}

impl Progress for ChannelProgress {
	fn message(&mut self, text: &str) {
		let _ = self.sender.send(Event::Message(text.to_owned()));
		self.context.request_repaint();
	}

	fn download(&mut self, received: u64, total: u64) {
		let _ = self.sender.send(Event::Download { received, total });
		self.context.request_repaint();
	}
}

#[derive(Debug)]
struct InstallerApp {
	installer: Result<Arc<Installer>, String>,
	status: Option<Status>,
	busy: bool,
	message: String,
	download_fraction: Option<f32>,
	result: Option<Result<Outcome, String>>,
	remove_settings: bool,
	confirm_uninstall: bool,
	sender: Sender<Event>,
	events: Receiver<Event>,
}

impl InstallerApp {
	fn new(context: &egui::Context, start: Option<Command>) -> Self {
		let mut visuals = egui::Visuals::dark();
		visuals.selection.bg_fill = ACCENT.gamma_multiply(0.6);
		context.set_visuals(visuals);

		let (sender, events) = channel();

		let mut app = Self {
			installer: Installer::new().map(Arc::new).map_err(|error| error.to_string()),
			status: None,
			busy: false,
			message: String::new(),
			download_fraction: None,
			result: None,
			remove_settings: false,
			confirm_uninstall: false,
			sender,
			events,
		};

		app.refresh_status(context);

		match start {
			Some(Command::Uninstall { purge }) => {
				app.remove_settings = purge;
				app.confirm_uninstall = true;
			}
			Some(Command::Install { .. } | Command::Update) => app.start(context, Action::Install),
			Some(Command::Status) | None => {}
		}

		app
	}

	fn refresh_status(&mut self, context: &egui::Context) {
		let Ok(installer) = &self.installer else {
			return;
		};

		let installer = Arc::clone(installer);
		let sender = self.sender.clone();
		let context = context.clone();

		self.message = "Checking for the latest release…".to_owned();

		thread::spawn(move || {
			let _ = sender.send(Event::Status(installer.status()));
			context.request_repaint();
		});
	}

	fn start(&mut self, context: &egui::Context, action: Action) {
		let Ok(installer) = &self.installer else {
			return;
		};

		let installer = Arc::clone(installer);
		let remove_settings = self.remove_settings;
		let mut progress = ChannelProgress {
			sender: self.sender.clone(),
			context: context.clone(),
		};

		self.busy = true;
		self.result = None;
		self.download_fraction = None;
		self.confirm_uninstall = false;

		thread::spawn(move || {
			let result = match action {
				Action::Install => installer.install(None, &mut progress),
				Action::Uninstall => installer.uninstall(remove_settings, &mut progress),
			};

			let _ = progress
				.sender
				.send(Event::Finished(result.map_err(|error| error.to_string())));
			progress.context.request_repaint();
		});
	}

	fn drain_events(&mut self, context: &egui::Context) {
		while let Ok(event) = self.events.try_recv() {
			match event {
				Event::Status(status) => {
					self.message.clear();
					self.status = Some(status);
				}
				Event::Message(text) => self.message = text,
				Event::Download { received, total } if total > 0 => {
					self.download_fraction = Some(received as f32 / total as f32);
				}
				Event::Download { .. } => {}
				Event::Finished(result) => {
					self.busy = false;
					self.download_fraction = None;
					self.message.clear();
					self.result = Some(result);
					self.refresh_status(context);
				}
			}
		}
	}

	fn status_grid(&self, ui: &mut Ui) {
		let Some(status) = &self.status else {
			ui.label(RichText::new(&self.message).weak());

			return;
		};

		Grid::new("status")
			.num_columns(2)
			.spacing([24.0, 6.0])
			.show(ui, |ui| {
				ui.label("System");
				ui.label(status.platform.to_string());
				ui.end_row();

				ui.label("Installed");
				ui.label(status.installed.as_deref().unwrap_or("not installed"));
				ui.end_row();

				ui.label("Latest release");

				match (&status.latest, &status.latest_error) {
					(Some(latest), _) if status.update_available() => {
						ui.label(RichText::new(format!("{latest} - update available")).color(ACCENT));
					}
					(Some(latest), _) => {
						ui.label(latest);
					}
					(None, Some(error)) => {
						ui.label(RichText::new(error).color(ui.visuals().error_fg_color));
					}
					(None, None) => {
						ui.label("unknown");
					}
				}

				ui.end_row();
			});
	}

	fn actions(&mut self, ui: &mut Ui) {
		let Some(status) = self.status.clone() else {
			return;
		};

		let installed = status.installed.is_some();
		let can_download = status.latest.is_some() && !self.busy;
		let button =
			|text: &str| Button::new(RichText::new(text).strong()).min_size(egui::vec2(140.0, BUTTON_HEIGHT));
		let context = ui.ctx().clone();

		ui.horizontal(|ui| {
			if !installed {
				if ui.add_enabled(can_download, button("Install")).clicked() {
					self.start(&context, Action::Install);
				}
			} else if status.update_available() {
				if ui.add_enabled(can_download, button("Update")).clicked() {
					self.start(&context, Action::Install);
				}
			} else if let Ok(installer) = &self.installer
				&& ui
					.add_enabled(!self.busy, button(&format!("Open {APP_NAME}")))
					.clicked()
			{
				let _ = system::launch(&installer.layout().binary);
			}

			if installed && ui.add_enabled(!self.busy, button("Uninstall…")).clicked() {
				self.confirm_uninstall = true;
			}
		});

		if self.confirm_uninstall && !self.busy {
			ui.add_space(8.0);
			ui.group(|ui| {
				ui.label(format!("Remove {APP_NAME} from this device?"));
				ui.checkbox(&mut self.remove_settings, "Also delete my settings");
				ui.horizontal(|ui| {
					if ui.button("Remove").clicked() {
						self.start(&context, Action::Uninstall);
					}

					if ui.button("Cancel").clicked() {
						self.confirm_uninstall = false;
					}
				});
			});
		}
	}

	fn progress(&self, ui: &mut Ui) {
		if self.busy {
			ui.label(&self.message);

			match self.download_fraction {
				Some(fraction) => ui.add(ProgressBar::new(fraction).show_percentage()),
				None => ui.add(ProgressBar::new(0.0).animate(true)),
			};
		}

		match &self.result {
			Some(Ok(outcome)) => {
				ui.label(RichText::new(describe(outcome)).color(ACCENT));
			}
			Some(Err(error)) => {
				ui.label(RichText::new(error).color(ui.visuals().error_fg_color));
			}
			None => {}
		}
	}
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Action {
	Install,
	Uninstall,
}

impl eframe::App for InstallerApp {
	fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
		let context = ui.ctx().clone();
		self.drain_events(&context);

		egui::CentralPanel::default().show(ui, |ui| {
			ui.add_space(8.0);
			ui.heading(RichText::new(APP_NAME).color(ACCENT).size(28.0));
			ui.label("Record, create and edit sound");
			ui.separator();

			if let Err(error) = &self.installer {
				ui.label(RichText::new(error).color(ui.visuals().error_fg_color));

				return;
			}

			self.status_grid(ui);
			ui.add_space(12.0);
			self.actions(ui);
			ui.add_space(12.0);
			self.progress(ui);

			ui.with_layout(Layout::bottom_up(Align::Max), |ui| {
				ui.label(
					RichText::new(concat!("Installer v", env!("CARGO_PKG_VERSION")))
						.weak()
						.small(),
				);
			});
		});
	}
}
