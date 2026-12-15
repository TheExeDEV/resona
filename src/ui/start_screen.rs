use std::path::{Path, PathBuf};
use std::time::SystemTime;

use eframe::egui::{
	self, Align2, Button, Color32, CornerRadius, FontId, Frame, Margin, RichText, ScrollArea, Sense,
	TextEdit, Ui, vec2,
};

use super::Theme;
use super::surface::{PanelTier, glass_central, glass_panel};
use super::widgets::{centered_button, wide_button};
use crate::config::{APP_NAME, ProjectSettings, RECOVERY_SUFFIX, recovery_dir};
use crate::project::PROJECT_EXTENSION;

const SIDEBAR_WIDTH: f32 = 300.0;
const PADDING: f32 = 20.0;
const CARD_SIZE: egui::Vec2 = vec2(260.0, 92.0);
const THUMBNAIL: f32 = 64.0;
const CARD_RADIUS: u8 = 8;
const CARD_CLOSE_SIZE: f32 = 20.0;
const CARD_CLOSE_INSET: f32 = 16.0;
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
	Discard(PathBuf),
	ChooseFolder,
	Continue,
}

#[derive(Clone, Debug)]
pub struct StartScreen {
	pub name: String,
	pub folder: PathBuf,
	pub template: Template,
	pub error: Option<String>,
	recovered: Vec<PathBuf>,
}

impl StartScreen {
	pub fn new(settings: &ProjectSettings) -> Self {
		Self {
			name: next_free_name(&settings.projects_folder),
			folder: settings.projects_folder.clone(),
			template: Template::default(),
			error: None,
			recovered: recovered_projects(),
		}
	}

	pub fn refresh_recovered(&mut self) {
		self.recovered = recovered_projects();
	}

	pub fn show(
		&mut self,
		ui: &mut Ui,
		theme: &Theme,
		settings: &mut ProjectSettings,
	) -> Option<StartAction> {
		let mut action = None;

		let sidebar = egui::Panel::left("start_sidebar")
			.resizable(false)
			.exact_size(SIDEBAR_WIDTH + 2.0 * PADDING);

		glass_panel(ui, sidebar, theme, PanelTier::Rail, |ui| {
			Frame::new()
				.inner_margin(Margin::same(PADDING as i8))
				.show(ui, |ui| {
					ui.vertical(|ui| self.sidebar(ui, theme, settings, &mut action));
				});
		});

		glass_central(ui, theme, |ui| {
			Frame::new()
				.inner_margin(Margin::same(PADDING as i8))
				.show(ui, |ui| {
					ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
						recent(ui, theme, settings, &mut action);
						recovered(ui, theme, &self.recovered, &mut action);
					});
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
		ui.label(RichText::new(APP_NAME).size(40.0).strong().color(theme.playhead));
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

		let create = Button::new(
			RichText::new("Create project")
				.strong()
				.size(15.0)
				.color(theme.background),
		)
		.fill(theme.accent);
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

fn recovered(ui: &mut Ui, theme: &Theme, files: &[PathBuf], action: &mut Option<StartAction>) {
	if files.is_empty() {
		return;
	}

	ui.add_space(20.0);
	ui.label(RichText::new("Unsaved work").size(18.0).strong());
	ui.label(RichText::new("Copies Resona kept while you worked. Open one and save it to keep it.").weak());
	ui.add_space(8.0);
	ui.horizontal_wrapped(|ui| {
		for path in files {
			if let Some(chosen) = card(ui, theme, path, CardKind::Recovered) {
				*action = Some(chosen);
			}
		}
	});
}

fn recovered_projects() -> Vec<PathBuf> {
	let Ok(entries) = std::fs::read_dir(recovery_dir()) else {
		return Vec::new();
	};
	let mut files: Vec<(SystemTime, PathBuf)> = entries
		.flatten()
		.map(|entry| entry.path())
		.filter(|path| {
			path.extension()
				.is_some_and(|extension| extension == PROJECT_EXTENSION)
		})
		.map(|path| {
			let modified = std::fs::metadata(&path)
				.and_then(|metadata| metadata.modified())
				.unwrap_or(SystemTime::UNIX_EPOCH);

			(modified, path)
		})
		.collect();

	files.sort_by_key(|(modified, _)| std::cmp::Reverse(*modified));
	files.into_iter().map(|(_, path)| path).collect()
}

fn recent(ui: &mut Ui, theme: &Theme, settings: &ProjectSettings, action: &mut Option<StartAction>) {
	ui.label(RichText::new("Recent projects").size(18.0).strong());
	ui.add_space(8.0);

	if settings.recent.is_empty() {
		ui.label(RichText::new("Projects you create or open appear here").weak());

		return;
	}

	ui.horizontal_wrapped(|ui| {
		for path in &settings.recent {
			if let Some(chosen) = card(ui, theme, path, CardKind::Recent) {
				*action = Some(chosen);
			}
		}
	});
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CardKind {
	Recent,
	Recovered,
}

fn card(ui: &mut Ui, theme: &Theme, path: &Path, kind: CardKind) -> Option<StartAction> {
	let stem = path
		.file_stem()
		.map(|stem| stem.to_string_lossy().into_owned())
		.unwrap_or_default();
	let name = match kind {
		CardKind::Recent => stem,
		CardKind::Recovered => readable_name(&stem),
	};
	let exists = path.exists();
	let (rect, response) = ui.allocate_exact_size(CARD_SIZE, Sense::click());
	let close_rect = egui::Rect::from_center_size(
		egui::pos2(rect.right() - CARD_CLOSE_INSET, rect.top() + CARD_CLOSE_INSET),
		egui::Vec2::splat(CARD_CLOSE_SIZE),
	);
	let close = ui.interact(close_rect, response.id.with("close"), Sense::click());
	let painter = ui.painter_at(rect);
	let hovered = response.hovered() || close.hovered();
	let fill = if hovered {
		ui.visuals().widgets.hovered.weak_bg_fill
	} else {
		ui.visuals().faint_bg_color
	};

	painter.rect_filled(rect, CornerRadius::same(CARD_RADIUS), fill);

	let thumbnail = egui::Rect::from_min_size(rect.min + vec2(12.0, 14.0), vec2(THUMBNAIL, THUMBNAIL));
	let color = theme.palette_color(name.bytes().map(usize::from).sum());

	painter.rect_filled(thumbnail, CornerRadius::same(CARD_RADIUS), color);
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
	let detail = match (exists, kind) {
		(false, _) => "File not found".to_owned(),
		(true, CardKind::Recent) => modified_label(path),
		(true, CardKind::Recovered) => format!("Unsaved copy, {}", modified_label(path).to_lowercase()),
	};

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
		detail,
		FontId::proportional(11.0),
		if exists {
			ui.visuals().weak_text_color()
		} else {
			ui.visuals().error_fg_color
		},
	);

	let dismiss = match kind {
		CardKind::Recent => StartAction::Forget(path.to_path_buf()),
		CardKind::Recovered => StartAction::Discard(path.to_path_buf()),
	};
	let dismiss_label = match kind {
		CardKind::Recent => "Remove from list",
		CardKind::Recovered => "Delete this copy",
	};

	if hovered {
		let close_fill = if close.hovered() {
			theme.meter_high.gamma_multiply(0.85)
		} else {
			Color32::from_white_alpha(18)
		};
		let arm = CARD_CLOSE_SIZE * 0.2;
		let stroke = egui::Stroke::new(1.5, Color32::from_white_alpha(220));
		let center = close_rect.center();

		painter.circle_filled(center, CARD_CLOSE_SIZE * 0.5, close_fill);
		painter.line_segment([center + vec2(-arm, -arm), center + vec2(arm, arm)], stroke);
		painter.line_segment([center + vec2(-arm, arm), center + vec2(arm, -arm)], stroke);
	}

	let mut action = None;

	if close.on_hover_text(dismiss_label).clicked() {
		return Some(dismiss);
	}

	let response = response.on_hover_text(path.display().to_string());

	if response.clicked() {
		action = Some(if exists {
			StartAction::Open(path.to_path_buf())
		} else {
			dismiss.clone()
		});
	}

	response.context_menu(|ui| {
		if exists && ui.button("Open").clicked() {
			action = Some(StartAction::Open(path.to_path_buf()));
			ui.close();
		}

		if ui.button(dismiss_label).clicked() {
			action = Some(dismiss.clone());
			ui.close();
		}
	});

	action
}

fn readable_name(stem: &str) -> String {
	let words = stem
		.strip_suffix(RECOVERY_SUFFIX)
		.unwrap_or(stem)
		.replace('-', " ");
	let mut letters = words.chars();

	letters
		.next()
		.map(|first| first.to_uppercase().chain(letters).collect())
		.unwrap_or_default()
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
		.find(|name| !crate::project::project_file_in(folder, name).exists() && !folder.join(name).exists())
		.unwrap_or_else(|| "Project".to_owned())
}
