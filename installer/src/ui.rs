use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;

use eframe::egui::{
	self, Align2, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Margin, Pos2, Rect,
	Response, RichText, Sense, Shape, Stroke, StrokeKind, Ui, epaint::RectShape, pos2, vec2,
};

use crate::actions::{Installer, Outcome, Progress, Status};
use crate::cli::{Command, describe};
use crate::{APP_NAME, system};

const WINDOW_SIZE: [f32; 2] = [520.0, 400.0];
const BASE: Color32 = Color32::from_rgb(0x0B, 0x0E, 0x14);
const CARD: Color32 = Color32::from_rgb(0x16, 0x1A, 0x22);
const ACCENT: Color32 = Color32::from_rgb(0x5C, 0xCB, 0xFF);
const DANGER: Color32 = Color32::from_rgb(0xFF, 0x4D, 0x3D);
const TEXT: Color32 = Color32::from_rgb(0xD9, 0xDD, 0xE6);
const TEXT_WEAK: Color32 = Color32::from_rgb(0x84, 0x8B, 0x99);
const LIGHTS: [(Pos2, f32, Color32); 3] = [
	(Pos2::new(0.08, 1.05), 0.55, Color32::from_rgb(0xFF, 0x5A, 0x36)),
	(Pos2::new(0.95, 0.95), 0.45, Color32::from_rgb(0xFF, 0xB5, 0x47)),
	(Pos2::new(0.85, -0.05), 0.5, Color32::from_rgb(0x46, 0xC8, 0xFF)),
];
const LIGHT_ALPHA: f32 = 0.16;
const PADDING: f32 = 24.0;
const CARD_RADIUS: u8 = 16;
const CARD_PADDING: i8 = 16;
const ROW_GAP: f32 = 8.0;
const BUTTON_HEIGHT: f32 = 40.0;
const PRIMARY_WIDTH: f32 = 180.0;
const SECONDARY_WIDTH: f32 = 120.0;
const PROGRESS_HEIGHT: f32 = 8.0;
const TITLE_SIZE: f32 = 34.0;
const INTERFACE_FONT: &str = "Inter";
const HEADING_FONT: &str = "Inter SemiBold";
const REGULAR: &[u8] = include_bytes!("../../assets/fonts/Inter-Regular.ttf");
const SEMIBOLD: &[u8] = include_bytes!("../../assets/fonts/Inter-SemiBold.ttf");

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
		apply_style(context);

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

		self.message = "Checking for the latest release...".to_owned();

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

	fn status_card(&self, ui: &mut Ui) {
		card(ui, |ui| {
			let Some(status) = &self.status else {
				ui.label(RichText::new(&self.message).color(TEXT_WEAK));

				return;
			};

			status_row(
				ui,
				"System",
				RichText::new(status.platform.to_string()).color(TEXT),
			);
			status_row(
				ui,
				"Installed",
				RichText::new(status.installed.as_deref().unwrap_or("Not installed")).color(
					if status.installed.is_some() {
						TEXT
					} else {
						TEXT_WEAK
					},
				),
			);

			let latest = match (&status.latest, &status.latest_error) {
				(Some(latest), _) if status.update_available() => {
					RichText::new(format!("{latest}, update available")).color(ACCENT)
				}
				(Some(latest), _) => RichText::new(latest).color(TEXT),
				(None, Some(error)) => RichText::new(error).color(DANGER),
				(None, None) => RichText::new("Unknown").color(TEXT_WEAK),
			};

			status_row(ui, "Latest release", latest);
		});
	}

	fn actions(&mut self, ui: &mut Ui) {
		let Some(status) = self.status.clone() else {
			return;
		};

		let installed = status.installed.is_some();
		let can_download = status.latest.is_some() && !self.busy;
		let context = ui.ctx().clone();

		ui.horizontal(|ui| {
			ui.spacing_mut().item_spacing.x = ROW_GAP;

			if !installed {
				if capsule(ui, "Install", Style::Primary, can_download).clicked() {
					self.start(&context, Action::Install);
				}
			} else if status.update_available() {
				if capsule(ui, "Update", Style::Primary, can_download).clicked() {
					self.start(&context, Action::Install);
				}
			} else if let Ok(installer) = &self.installer
				&& capsule(ui, &format!("Open {APP_NAME}"), Style::Primary, !self.busy).clicked()
			{
				let _ = system::launch(&installer.layout().binary);
			}

			if installed && capsule(ui, "Uninstall", Style::Secondary, !self.busy).clicked() {
				self.confirm_uninstall = true;
			}
		});

		if self.confirm_uninstall && !self.busy {
			ui.add_space(ROW_GAP * 2.0);
			card(ui, |ui| {
				ui.label(RichText::new(format!("Remove {APP_NAME} from this computer?")).color(TEXT));
				ui.checkbox(&mut self.remove_settings, "Also delete my settings");
				ui.add_space(ROW_GAP);
				ui.horizontal(|ui| {
					if capsule(ui, "Remove", Style::Danger, true).clicked() {
						self.start(&context, Action::Uninstall);
					}

					if capsule(ui, "Cancel", Style::Secondary, true).clicked() {
						self.confirm_uninstall = false;
					}
				});
			});
		}
	}

	fn progress(&self, ui: &mut Ui) {
		if self.busy {
			ui.label(RichText::new(&self.message).color(TEXT_WEAK));
			ui.add_space(ROW_GAP);
			progress_bar(ui, self.download_fraction);
		}

		match &self.result {
			Some(Ok(outcome)) => {
				ui.label(RichText::new(describe(outcome)).color(ACCENT));
			}
			Some(Err(error)) => {
				ui.label(RichText::new(error).color(DANGER));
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Style {
	Primary,
	Secondary,
	Danger,
}

impl eframe::App for InstallerApp {
	fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
		let context = ui.ctx().clone();
		self.drain_events(&context);

		let frame = egui::Frame::NONE
			.fill(BASE)
			.inner_margin(Margin::same(PADDING as i8));

		egui::CentralPanel::default().frame(frame).show(ui, |ui| {
			paint_lights(ui);
			ui.label(
				RichText::new(APP_NAME)
					.family(FontFamily::Name(HEADING_FONT.into()))
					.size(TITLE_SIZE)
					.color(Color32::WHITE),
			);
			ui.label(RichText::new("Record, create and edit sound").color(TEXT_WEAK));
			ui.add_space(PADDING);

			if let Err(error) = &self.installer {
				ui.label(RichText::new(error).color(DANGER));

				return;
			}

			self.status_card(ui);
			ui.add_space(PADDING);
			self.actions(ui);
			ui.add_space(ROW_GAP * 2.0);
			self.progress(ui);

			let footer = pos2(ui.max_rect().right(), ui.max_rect().bottom());

			ui.painter().text(
				footer,
				Align2::RIGHT_BOTTOM,
				concat!("Installer ", env!("CARGO_PKG_VERSION")),
				FontId::proportional(11.0),
				TEXT_WEAK,
			);
		});
	}
}

fn apply_style(context: &egui::Context) {
	let mut fonts = FontDefinitions::default();

	fonts.font_data.insert(
		INTERFACE_FONT.to_owned(),
		Arc::new(FontData::from_static(REGULAR)),
	);
	fonts
		.font_data
		.insert(HEADING_FONT.to_owned(), Arc::new(FontData::from_static(SEMIBOLD)));
	fonts
		.families
		.entry(FontFamily::Proportional)
		.or_default()
		.insert(0, INTERFACE_FONT.to_owned());
	fonts.families.insert(
		FontFamily::Name(HEADING_FONT.into()),
		vec![HEADING_FONT.to_owned(), INTERFACE_FONT.to_owned()],
	);
	context.set_fonts(fonts);

	let mut visuals = egui::Visuals::dark();
	visuals.panel_fill = BASE;
	visuals.override_text_color = Some(TEXT);
	visuals.selection.bg_fill = ACCENT.gamma_multiply(0.5);
	visuals.selection.stroke = Stroke::new(1.0, ACCENT);
	visuals.widgets.inactive.bg_fill = Color32::from_white_alpha(16);
	visuals.widgets.hovered.bg_fill = Color32::from_white_alpha(30);
	visuals.widgets.active.bg_fill = ACCENT.gamma_multiply(0.7);

	context.all_styles_mut(|style| {
		style.visuals = visuals.clone();
		style.spacing.item_spacing = vec2(ROW_GAP, ROW_GAP);
	});
}

fn paint_lights(ui: &Ui) {
	let screen = ui.ctx().content_rect();
	let painter = ui.ctx().layer_painter(egui::LayerId::background());
	let short = screen.size().min_elem();

	painter.rect_filled(screen, CornerRadius::ZERO, BASE);

	for (anchor, radius, color) in LIGHTS {
		let center = screen.min + vec2(anchor.x * screen.width(), anchor.y * screen.height());
		let size = short * radius;
		let glow = RectShape::filled(
			Rect::from_center_size(center, egui::Vec2::splat(size)),
			CornerRadius::same(u8::MAX),
			color.gamma_multiply(LIGHT_ALPHA),
		)
		.with_blur_width(size);

		painter.add(glow);
	}
}

fn card<R>(ui: &mut Ui, add_contents: impl FnOnce(&mut Ui) -> R) -> R {
	let shadow = ui.painter().add(Shape::Noop);
	let response = egui::Frame::NONE
		.fill(CARD.gamma_multiply(0.85))
		.stroke(Stroke::new(1.0, Color32::from_white_alpha(18)))
		.corner_radius(CornerRadius::same(CARD_RADIUS))
		.inner_margin(Margin::same(CARD_PADDING))
		.show(ui, |ui| {
			ui.set_width(ui.available_width());
			add_contents(ui)
		});
	let rect = response.response.rect;

	ui.painter().set(
		shadow,
		RectShape::filled(
			rect.translate(vec2(0.0, 8.0)),
			CornerRadius::same(CARD_RADIUS),
			Color32::from_black_alpha(110),
		)
		.with_blur_width(24.0),
	);
	ui.painter().hline(
		rect.shrink2(vec2(f32::from(CARD_RADIUS), 0.0)).x_range(),
		rect.top() + 0.5,
		Stroke::new(1.0, Color32::from_white_alpha(36)),
	);

	response.inner
}

fn status_row(ui: &mut Ui, label: &str, value: RichText) {
	ui.horizontal(|ui| {
		ui.label(RichText::new(label).color(TEXT_WEAK));
		ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
			ui.label(value);
		});
	});
}

fn capsule(ui: &mut Ui, text: &str, style: Style, enabled: bool) -> Response {
	let width = match style {
		Style::Primary => PRIMARY_WIDTH,
		Style::Secondary | Style::Danger => SECONDARY_WIDTH,
	};
	let sense = if enabled { Sense::click() } else { Sense::hover() };
	let (rect, response) = ui.allocate_exact_size(vec2(width, BUTTON_HEIGHT), sense);
	let hover = ui.ctx().animate_bool(response.id, enabled && response.hovered());
	let pressed = enabled && response.is_pointer_button_down_on();
	let body = if pressed { rect.shrink(1.0) } else { rect };
	let radius = CornerRadius::same((BUTTON_HEIGHT * 0.5) as u8);
	let painter = ui.painter();
	let opacity = if enabled { 1.0 } else { 0.4 };
	let (fill, text_color) = match style {
		Style::Primary => (ACCENT.lerp_to_gamma(Color32::WHITE, hover * 0.15), BASE),
		Style::Danger => (DANGER.lerp_to_gamma(Color32::WHITE, hover * 0.15), Color32::WHITE),
		Style::Secondary => (Color32::from_white_alpha((14.0 + 16.0 * hover) as u8), TEXT),
	};

	if style != Style::Secondary && enabled {
		painter.add(
			RectShape::filled(body.expand(2.0), radius, fill.gamma_multiply(0.35 + 0.2 * hover))
				.with_blur_width(16.0),
		);
	}

	painter.rect_filled(body, radius, fill.gamma_multiply(opacity));
	painter.rect_stroke(
		body,
		radius,
		Stroke::new(
			1.0,
			Color32::from_white_alpha(if style == Style::Secondary { 24 } else { 60 }),
		),
		StrokeKind::Inside,
	);
	painter.text(
		body.center(),
		Align2::CENTER_CENTER,
		text,
		FontId::new(14.0, FontFamily::Name(HEADING_FONT.into())),
		text_color.gamma_multiply(opacity),
	);

	if enabled && response.hovered() {
		ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
	}

	response
}

fn progress_bar(ui: &mut Ui, fraction: Option<f32>) {
	let width = ui.available_width();
	let (rect, _) = ui.allocate_exact_size(vec2(width, PROGRESS_HEIGHT), Sense::hover());
	let radius = CornerRadius::same((PROGRESS_HEIGHT * 0.5) as u8);
	let painter = ui.painter();
	let time = ui.input(|input| input.time) as f32;
	let fill = match fraction {
		Some(fraction) => Rect::from_min_size(
			rect.min,
			vec2(rect.width() * fraction.clamp(0.0, 1.0), rect.height()),
		),
		None => {
			let span = rect.width() * 0.3;
			let left = rect.left() + (time * 0.6).fract() * (rect.width() + span) - span;

			Rect::from_min_max(
				pos2(left.max(rect.left()), rect.top()),
				pos2((left + span).min(rect.right()), rect.bottom()),
			)
		}
	};

	painter.rect_filled(rect, radius, Color32::from_black_alpha(120));

	if fill.width() > 0.0 {
		painter.add(
			RectShape::filled(fill.expand(1.0), radius, ACCENT.gamma_multiply(0.4)).with_blur_width(10.0),
		);
		painter.rect_filled(fill, radius, ACCENT);
	}

	ui.ctx().request_repaint();
}
