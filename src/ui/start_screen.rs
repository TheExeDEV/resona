use std::path::{Path, PathBuf};
use std::time::SystemTime;

use eframe::egui::{
	self, Align2, Button, Color32, CornerRadius, FontId, Frame, Margin, RichText, ScrollArea, Sense,
	TextEdit, Ui, vec2,
};

use super::Theme;
use super::widgets::{centered_button, wide_button};
use crate::config::{APP_NAME, ProjectSettings};

const SIDEBAR_WIDTH: f32 = 300.0;
const PADDING: f32 = 20.0;
const CARD_SIZE: egui::Vec2 = vec2(260.0, 92.0);
const THUMBNAIL: f32 = 64.0;
const SECONDS_PER_DAY: u64 = 86_400;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Template {
	Empty,
	#[default]
	Beat,
}

impl Template {
	const ALL: [Self; 2] = [Self::Beat, Self::Empty];

	const fn label(self) -> &'static str {
		match self {
			Self::Beat => "Basic beat (drums and synth)",
			Self::Empty => "Empty project",
		}
	}
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StartAction {
	Create {
		name: String,
		folder: PathBuf,
		template: Template,
	},
	Browse,
	Open(PathBuf),
	Forget(PathBuf),
	ChooseFolder,
	Continue,
}

#[derive(Clone, Debug)]
pub struct StartScreen {
	pub name: String,
	pub folder: PathBuf,
	pub template: Template,
	pub error: Option<String>,
}

impl StartScreen {
	pub fn new(settings: &ProjectSettings) -> Self {
		Self {
			name: next_free_name(&settings.projects_folder),
			folder: settings.projects_folder.clone(),
			template: Template::default(),
			error: None,
		}
	}

	pub fn show(
		&mut self,
		ui: &mut Ui,
		theme: &Theme,
		settings: &mut ProjectSettings,
	) -> Option<StartAction> {
		let mut action = None;

		egui::Panel::left("start_sidebar")
			.resizable(false)
			.exact_size(SIDEBAR_WIDTH + 2.0 * PADDING)
			.show(ui, |ui| {
				Frame::new()
					.inner_margin(Margin::same(PADDING as i8))
					.show(ui, |ui| {
						ui.vertical(|ui| self.sidebar(ui, theme, settings, &mut action));
					});
			});

		egui::CentralPanel::default().show(ui, |ui| {
			Frame::new()
				.inner_margin(Margin::same(PADDING as i8))
				.show(ui, |ui| {
					ui.vertical(|ui| recent(ui, theme, settings, &mut action));
				});
		});

		action
	}

	fn sidebar(
		&mut self,
		ui: &mut Ui,
		theme: &Theme,
		settings: &mut ProjectSettings,
		action: &mut Option<StartAction>,
	) {
		ui.label(RichText::new(APP_NAME).size(34.0).strong().color(theme.accent));
		ui.label(RichText::new("Record, create and edit sound").weak());
		ui.add_space(24.0);

		ui.label(RichText::new("New project").size(18.0).strong());
		ui.add_space(6.0);
		ui.label("Name");
		ui.add(TextEdit::singleline(&mut self.name).desired_width(f32::INFINITY));
		ui.label("Location");
		ui.horizontal(|ui| {
			ui.label(RichText::new(self.folder.display().to_string()).small().weak());
		});

		if wide_button(ui, vec2(SIDEBAR_WIDTH, 22.0), "Change folder…").clicked() {
			*action = Some(StartAction::ChooseFolder);
		}

		ui.add_space(4.0);
		ui.label("Template");

		for template in Template::ALL {
			ui.radio_value(&mut self.template, template, template.label());
		}

		ui.add_space(10.0);

		let create = Button::new(RichText::new("Create project").strong().size(15.0))
			.fill(theme.accent.gamma_multiply(0.7));
		let enabled = !self.name.trim().is_empty();

		if ui
			.add_enabled_ui(enabled, |ui| {
				centered_button(ui, vec2(SIDEBAR_WIDTH, 36.0), create)
			})
			.inner
			.clicked()
		{
			*action = Some(StartAction::Create {
				name: self.name.trim().to_owned(),
				folder: self.folder.clone(),
				template: self.template,
			});
		}

		if let Some(error) = &self.error {
			ui.colored_label(ui.visuals().error_fg_color, error);
		}

		ui.add_space(18.0);

		if wide_button(
			ui,
			vec2(SIDEBAR_WIDTH, 32.0),
			RichText::new("Open project…").size(15.0),
		)
		.clicked()
		{
			*action = Some(StartAction::Browse);
		}

		ui.add_space(6.0);

		if wide_button(ui, vec2(SIDEBAR_WIDTH, 28.0), "Continue without saving")
			.on_hover_text("Open a scratch project; you can save it later")
			.clicked()
		{
			*action = Some(StartAction::Continue);
		}

		ui.add_space(18.0);
		ui.checkbox(&mut settings.show_start_screen, "Show this screen at startup");
	}

	pub fn set_folder(&mut self, folder: PathBuf) {
		self.name = next_free_name(&folder);
		self.folder = folder;
	}
}

fn recent(ui: &mut Ui, theme: &Theme, settings: &ProjectSettings, action: &mut Option<StartAction>) {
	ui.label(RichText::new("Recent projects").size(18.0).strong());
	ui.add_space(8.0);

	if settings.recent.is_empty() {
		ui.label(RichText::new("Projects you create or open appear here").weak());

		return;
	}

	ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
		ui.horizontal_wrapped(|ui| {
			for path in &settings.recent {
				if let Some(chosen) = card(ui, theme, path) {
					*action = Some(chosen);
				}
			}
		});
	});
}

fn card(ui: &mut Ui, theme: &Theme, path: &Path) -> Option<StartAction> {
	let name = path
		.file_stem()
		.map(|stem| stem.to_string_lossy().into_owned())
		.unwrap_or_default();
	let exists = path.exists();
	let (rect, response) = ui.allocate_exact_size(CARD_SIZE, Sense::click());
	let painter = ui.painter_at(rect);
	let hovered = response.hovered();
	let fill = if hovered {
		ui.visuals().widgets.hovered.weak_bg_fill
	} else {
		ui.visuals().faint_bg_color
	};

	painter.rect_filled(rect, CornerRadius::same(6), fill);

	let thumbnail = egui::Rect::from_min_size(rect.min + vec2(12.0, 14.0), vec2(THUMBNAIL, THUMBNAIL));
	let color = theme.palette_color(name.bytes().map(usize::from).sum());

	painter.rect_filled(thumbnail, CornerRadius::same(6), color);
	painter.text(
		thumbnail.center(),
		Align2::CENTER_CENTER,
		name.chars()
			.next()
			.map(|first| first.to_uppercase().to_string())
			.unwrap_or_default(),
		FontId::proportional(30.0),
		Color32::WHITE,
	);

	let text_left = thumbnail.right() + 12.0;
	painter.text(
		egui::pos2(text_left, rect.top() + 18.0),
		Align2::LEFT_TOP,
		&name,
		FontId::proportional(15.0),
		ui.visuals().strong_text_color(),
	);
	painter.text(
		egui::pos2(text_left, rect.top() + 42.0),
		Align2::LEFT_TOP,
		if exists {
			modified_label(path)
		} else {
			"File not found".to_owned()
		},
		FontId::proportional(11.0),
		if exists {
			ui.visuals().weak_text_color()
		} else {
			ui.visuals().error_fg_color
		},
	);

	let response = response.on_hover_text(path.display().to_string());
	let mut action = None;

	if response.clicked() {
		action = Some(if exists {
			StartAction::Open(path.to_path_buf())
		} else {
			StartAction::Forget(path.to_path_buf())
		});
	}

	response.context_menu(|ui| {
		if ui.button("Remove from list").clicked() {
			action = Some(StartAction::Forget(path.to_path_buf()));
			ui.close();
		}
	});

	action
}

fn modified_label(path: &Path) -> String {
	let Some(age) = std::fs::metadata(path)
		.and_then(|metadata| metadata.modified())
		.ok()
		.and_then(|modified| SystemTime::now().duration_since(modified).ok())
	else {
		return String::new();
	};

	match age.as_secs() / SECONDS_PER_DAY {
		0 => "Edited today".to_owned(),
		1 => "Edited yesterday".to_owned(),
		days => format!("Edited {days} days ago"),
	}
}

pub fn next_free_name(folder: &Path) -> String {
	(1..)
		.map(|number| format!("Project {number}"))
		.find(|name| !folder.join(name).exists())
		.unwrap_or_else(|| "Project".to_owned())
}
