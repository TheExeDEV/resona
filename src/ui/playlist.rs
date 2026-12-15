use std::collections::BTreeSet;

use eframe::egui::{
	self, Align2, Color32, CornerRadius, CursorIcon, FontId, Key, Modifiers, PointerButton, Pos2, Rect,
	RichText, ScrollArea, Sense, Stroke, StrokeKind, TextEdit, Ui, pos2, vec2,
};

use super::{CenterTab, Studio, Theme, UiAction};
use crate::engine::{EngineCommand, frames_per_beat};
use crate::project::{ClipSource, PlayMode, PlaylistClip, Project};

const PICKER_WIDTH: f32 = 170.0;
const HEADER_WIDTH: f32 = 150.0;
const RULER_HEIGHT: f32 = 24.0;
const OVERVIEW_HEIGHT: f32 = 22.0;
const OVERVIEW_MIN_BARS: u32 = 16;
const OVERVIEW_PADDING_BARS: u32 = 4;
const CLIP_TITLE_HEIGHT: f32 = 14.0;
const RESIZE_HANDLE: f32 = 7.0;
const MIN_STEP_WIDTH: f32 = 1.5;
const MAX_STEP_WIDTH: f32 = 48.0;
const ZOOM_FACTOR: f32 = 1.15;
const LABEL_FONT: f32 = 11.0;
const LIST_ROW_HEIGHT: f32 = 28.0;
const LIST_ROW_GAP: f32 = 2.0;
const LIST_ROW_INSET: f32 = 10.0;
const LIST_ROW_RADIUS: u8 = 7;
const LIST_MARK_SIZE: f32 = 9.0;
const KEY_GAP: f32 = 2.0;
const KEY_RADIUS: u8 = 4;
const KEY_LIP_WIDTH: f32 = 7.0;
const KEY_PRESS_DEPTH: f32 = 3.0;
const KEY_HOVER_LIGHT: f32 = 0.35;
const SWATCH_SIZE: f32 = 9.0;
const KEYBED: Color32 = Color32::from_rgb(0x0E, 0x10, 0x15);
const IVORY_TOP: Color32 = Color32::from_rgb(0xF1, 0xF2, 0xF5);
const IVORY_BOTTOM: Color32 = Color32::from_rgb(0xCF, 0xD3, 0xDB);
const IVORY_LIP: Color32 = Color32::from_rgb(0xA9, 0xAE, 0xB9);
const EBONY_TOP: Color32 = Color32::from_rgb(0x34, 0x38, 0x43);
const EBONY_BOTTOM: Color32 = Color32::from_rgb(0x1C, 0x1F, 0x26);
const EBONY_LIP: Color32 = Color32::from_rgb(0x12, 0x14, 0x19);
const KEY_TEXT: Color32 = Color32::from_rgb(0x1B, 0x1E, 0x25);
const KEY_TEXT_MUTED: Color32 = Color32::from_rgb(0x7A, 0x80, 0x8D);
const LED_HOUSING: Color32 = Color32::from_rgb(0x2A, 0x2D, 0x34);
const LED_ON: Color32 = Color32::from_rgb(0x6B, 0xE0, 0x4A);
const LED_OFF: Color32 = Color32::from_rgb(0x1E, 0x3A, 0x18);
const MUTE_LED_SIZE: f32 = 10.0;
const PREVIEW_SAMPLES_PER_COLUMN: usize = 48;
const AUDIO_PALETTE_OFFSET: usize = 5;
const CLIP_BODY_MIX: f32 = 0.42;
const CLIP_TITLE_MIX: f32 = 0.8;
const FOLLOW_MARGIN: f32 = 0.85;
const FOLLOW_RESTART: f32 = 0.1;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Snap {
	#[default]
	Beat,
	Bar,
	Step,
}

impl Snap {
	const ALL: [Self; 3] = [Self::Bar, Self::Beat, Self::Step];

	const fn label(self) -> &'static str {
		match self {
			Self::Bar => "Bar",
			Self::Beat => "Beat",
			Self::Step => "Step",
		}
	}

	fn steps(self, project: &Project) -> u32 {
		match self {
			Self::Bar => project.steps_per_bar(),
			Self::Beat => project.steps_per_beat(),
			Self::Step => 1,
		}
	}
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Drag {
	Move { clip: usize, grab_steps: f32 },
	Resize { clip: usize },
	Marquee { origin: Pos2 },
	Seek,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Tool {
	#[default]
	Select,
	Draw,
}

impl Tool {
	const ALL: [Self; 2] = [Self::Select, Self::Draw];

	const fn label(self) -> &'static str {
		match self {
			Self::Select => "Select",
			Self::Draw => "Draw",
		}
	}

	const fn hint(self) -> &'static str {
		match self {
			Self::Select => {
				"Click to select, drag on empty space to select several clips, double-click to add (B to switch)"
			}
			Self::Draw => "Click to paint the current pattern or sound (B to switch)",
		}
	}
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MenuTarget {
	Clip(usize),
	Track(usize),
	Empty { track: usize, step: u32 },
}

#[derive(Clone, Debug)]
pub struct PlaylistState {
	step_width: f32,
	track_height: f32,
	scroll: egui::Vec2,
	snap: Snap,
	brush: Option<ClipSource>,
	drag: Option<Drag>,
	selected: BTreeSet<usize>,
	marquee: Option<Rect>,
	tool: Tool,
	menu: Option<MenuTarget>,
	follow: bool,
}

impl PlaylistState {
	fn select_only(&mut self, clip: usize) {
		self.selected.clear();
		self.selected.insert(clip);
	}

	fn focus(&mut self, clip: usize) {
		if !self.selected.contains(&clip) {
			self.select_only(clip);
		}
	}

	pub fn new(step_width: f32, track_height: f32) -> Self {
		Self {
			step_width: step_width.clamp(MIN_STEP_WIDTH, MAX_STEP_WIDTH),
			track_height: track_height.max(20.0),
			scroll: egui::Vec2::ZERO,
			snap: Snap::default(),
			brush: Some(ClipSource::Pattern(0)),
			drag: None,
			selected: BTreeSet::new(),
			marquee: None,
			tool: Tool::default(),
			menu: None,
			follow: true,
		}
	}

	pub fn set_brush(&mut self, source: ClipSource) {
		self.brush = Some(source);
	}
}

struct Geometry {
	area: Rect,
	overview: Rect,
	ruler: Rect,
	grid: Rect,
	step_width: f32,
	track_height: f32,
	scroll: egui::Vec2,
}

impl Geometry {
	fn x_of(&self, step: f32) -> f32 {
		self.grid.left() + step * self.step_width - self.scroll.x
	}

	fn y_of(&self, track: usize) -> f32 {
		self.grid.top() + track as f32 * self.track_height - self.scroll.y
	}

	fn step_at(&self, x: f32) -> f32 {
		((x - self.grid.left() + self.scroll.x) / self.step_width).max(0.0)
	}

	fn track_at(&self, y: f32) -> usize {
		((y - self.grid.top() + self.scroll.y) / self.track_height).max(0.0) as usize
	}

	fn clip_rect(&self, clip: &PlaylistClip) -> Rect {
		Rect::from_min_max(
			pos2(self.x_of(clip.start as f32), self.y_of(clip.track) + 1.0),
			pos2(
				self.x_of(clip.end() as f32),
				self.y_of(clip.track) + self.track_height - 1.0,
			),
		)
	}
}

pub fn show(ui: &mut Ui, studio: &mut Studio<'_>, state: &mut PlaylistState) {
	header(ui, studio, state);
	ui.separator();

	ui.horizontal_top(|ui| {
		ui.vertical(|ui| {
			ui.set_width(PICKER_WIDTH);
			picker(ui, studio, state);
		});
		ui.separator();
		arrangement(ui, studio, state);
	});

	handle_delete_key(ui, studio, state);
	handle_tool_key(ui, state);
}

fn handle_tool_key(ui: &Ui, state: &mut PlaylistState) {
	if ui.ctx().egui_wants_keyboard_input() {
		return;
	}

	if ui.input_mut(|input| input.consume_key(Modifiers::NONE, Key::B)) {
		state.tool = match state.tool {
			Tool::Select => Tool::Draw,
			Tool::Draw => Tool::Select,
		};
	}
}

fn header(ui: &mut Ui, studio: &mut Studio<'_>, state: &mut PlaylistState) {
	ui.horizontal(|ui| {
		ui.heading("Playlist");
		ui.label(RichText::new("Arrangement").weak());
		ui.separator();

		for tool in Tool::ALL {
			ui.selectable_value(&mut state.tool, tool, tool.label())
				.on_hover_text(tool.hint());
		}

		ui.separator();
		ui.label("Snap");

		for snap in Snap::ALL {
			ui.selectable_value(&mut state.snap, snap, snap.label());
		}

		ui.separator();

		if ui.button("-").on_hover_text("Zoom out (Ctrl + wheel)").clicked() {
			state.step_width = (state.step_width / ZOOM_FACTOR).max(MIN_STEP_WIDTH);
		}

		if ui.button("+").on_hover_text("Zoom in (Ctrl + wheel)").clicked() {
			state.step_width = (state.step_width * ZOOM_FACTOR).min(MAX_STEP_WIDTH);
		}

		ui.toggle_value(&mut state.follow, "Follow")
			.on_hover_text("Scroll with the playhead while playing");
		ui.separator();

		if studio.project.mode() != PlayMode::Song
			&& ui
				.button("Switch to SONG")
				.on_hover_text("Play the arrangement instead of the pattern")
				.clicked()
		{
			studio.project.set_mode(PlayMode::Song, studio.commands);
		}
	});
}

fn picker(ui: &mut Ui, studio: &mut Studio<'_>, state: &mut PlaylistState) {
	ScrollArea::vertical()
		.id_salt("playlist_picker")
		.auto_shrink([false, false])
		.show(ui, |ui| {
			ui.spacing_mut().item_spacing.y = LIST_ROW_GAP;
			ui.label(RichText::new("Patterns").strong());

			for (index, pattern) in studio.project.patterns().iter().enumerate() {
				let source = ClipSource::Pattern(index);
				let color = studio.theme.palette_color(pattern.color);

				if list_row(
					ui,
					studio.theme,
					&pattern.name,
					RowMark::Color(color),
					state.brush == Some(source),
				)
				.clicked()
				{
					state.brush = Some(source);
					studio.actions.push(UiAction::SelectPattern(index));
				}
			}

			if list_row(ui, studio.theme, "New pattern", RowMark::Add, false).clicked() {
				let index = studio.project.add_pattern(studio.commands);
				state.brush = Some(ClipSource::Pattern(index));
			}

			ui.add_space(8.0);
			ui.label(RichText::new("Audio clips").strong());

			let audio: Vec<(usize, String)> = studio
				.project
				.audio_sources()
				.map(|channel| (channel.slot, channel.name.clone()))
				.collect();

			if audio.is_empty() {
				ui.label(
					RichText::new("Record or import a sound to place it here")
						.weak()
						.small(),
				);
			}

			for (slot, name) in audio {
				let source = ClipSource::Audio(slot);
				let color = studio.theme.palette_color(slot + AUDIO_PALETTE_OFFSET);

				if list_row(
					ui,
					studio.theme,
					&name,
					RowMark::Color(color),
					state.brush == Some(source),
				)
				.clicked()
				{
					state.brush = Some(source);
				}
			}
		});
}

#[derive(Clone, Copy, Debug)]
enum RowMark {
	Color(Color32),
	Add,
}

fn list_row(ui: &mut Ui, theme: &Theme, label: &str, mark: RowMark, selected: bool) -> egui::Response {
	let size = vec2(ui.available_width(), LIST_ROW_HEIGHT);
	let (rect, response) = ui.allocate_exact_size(size, Sense::click());
	let painter = ui.painter();
	let hovered = response.hovered();
	let fill = if selected {
		Color32::from_white_alpha(16)
	} else if hovered {
		Color32::from_white_alpha(7)
	} else {
		Color32::TRANSPARENT
	};
	let mark_center = pos2(
		rect.left() + LIST_ROW_INSET + LIST_MARK_SIZE * 0.5,
		rect.center().y,
	);
	let text_color = match (mark, selected) {
		(RowMark::Add, _) => ui.visuals().weak_text_color(),
		(_, true) => Color32::WHITE,
		(_, false) => ui.visuals().text_color(),
	};

	painter.rect_filled(rect, CornerRadius::same(LIST_ROW_RADIUS), fill);

	if selected {
		let bar = Rect::from_min_size(rect.left_top() + vec2(0.0, 6.0), vec2(2.5, rect.height() - 12.0));
		painter.rect_filled(bar, CornerRadius::same(1), theme.accent);
	}

	match mark {
		RowMark::Color(color) => {
			painter.circle_filled(mark_center, LIST_MARK_SIZE * 0.5, color);
		}
		RowMark::Add => {
			let arm = LIST_MARK_SIZE * 0.45;
			let stroke = Stroke::new(1.5, text_color);

			painter.line_segment(
				[mark_center - vec2(arm, 0.0), mark_center + vec2(arm, 0.0)],
				stroke,
			);
			painter.line_segment(
				[mark_center - vec2(0.0, arm), mark_center + vec2(0.0, arm)],
				stroke,
			);
		}
	}

	painter.text(
		pos2(mark_center.x + LIST_MARK_SIZE * 0.5 + 9.0, rect.center().y),
		Align2::LEFT_CENTER,
		label,
		FontId::proportional(13.0),
		text_color,
	);

	if hovered {
		ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
	}

	response
}

fn source_color(theme: &Theme, project: &Project, source: ClipSource) -> Color32 {
	match source {
		ClipSource::Pattern(index) => theme.palette_color(
			project
				.patterns()
				.get(index)
				.map_or(index, |pattern| pattern.color),
		),
		ClipSource::Audio(slot) => theme.palette_color(slot + AUDIO_PALETTE_OFFSET),
	}
}

fn arrangement(ui: &mut Ui, studio: &mut Studio<'_>, state: &mut PlaylistState) {
	let size = ui.available_size();
	let (area, response) = ui.allocate_exact_size(size, Sense::click_and_drag());
	let overview = Rect::from_min_max(
		pos2(area.left() + HEADER_WIDTH, area.top()),
		pos2(area.right(), area.top() + OVERVIEW_HEIGHT),
	);
	let ruler = Rect::from_min_max(
		pos2(overview.left(), overview.bottom()),
		pos2(area.right(), overview.bottom() + RULER_HEIGHT),
	);
	let grid = Rect::from_min_max(pos2(area.left() + HEADER_WIDTH, ruler.bottom()), area.max);
	let overview_response = ui.interact(overview, response.id.with("overview"), Sense::click_and_drag());

	handle_scroll(ui, &response, state, grid, studio.project);
	handle_overview(&overview_response, studio, state, overview, grid);
	follow_playhead(studio, state, grid);

	let geometry = Geometry {
		area,
		overview,
		ruler,
		grid,
		step_width: state.step_width,
		track_height: state.track_height,
		scroll: state.scroll,
	};
	let painter = ui.painter_at(area);

	painter.rect_filled(area, CornerRadius::ZERO, studio.theme.background);
	paint_grid(&painter, &geometry, studio.project, studio.theme);
	paint_clips(&painter, &geometry, studio, &state.selected);

	if let Some(area) = state.marquee {
		let accent = studio.theme.accent;

		painter.rect(
			area,
			CornerRadius::same(3),
			accent.gamma_multiply(0.12),
			Stroke::new(1.0, accent.gamma_multiply(0.8)),
			StrokeKind::Inside,
		);
	}
	paint_ruler(ui, &painter, &geometry, studio.project);
	paint_overview(ui, &painter, &geometry, studio, state);
	paint_playhead(&painter, &geometry, studio);
	paint_headers(ui, &painter, &geometry, studio);

	handle_pointer(ui, &response, &geometry, studio, state);
	context_menu(&response, studio, state);
}

fn handle_scroll(
	ui: &Ui,
	response: &egui::Response,
	state: &mut PlaylistState,
	grid: Rect,
	project: &Project,
) {
	if !response.hovered() {
		return;
	}

	let (delta, zoom, horizontal, pointer) = ui.input(|input| {
		(
			input.smooth_scroll_delta,
			input.modifiers.command,
			input.modifiers.shift,
			input.pointer.hover_pos(),
		)
	});

	if zoom && delta.y != 0.0 {
		let pointer_x = pointer.map_or(grid.left(), |position| position.x) - grid.left();
		let pointer_step = (pointer_x + state.scroll.x) / state.step_width;
		let factor = if delta.y > 0.0 {
			ZOOM_FACTOR
		} else {
			1.0 / ZOOM_FACTOR
		};

		state.step_width = (state.step_width * factor).clamp(MIN_STEP_WIDTH, MAX_STEP_WIDTH);
		state.scroll.x = pointer_step * state.step_width - pointer_x;
	} else if horizontal {
		state.scroll.x -= delta.y + delta.x;
	} else {
		state.scroll.x -= delta.x;
		state.scroll.y -= delta.y;
	}

	let content_height = project.playlist().tracks.len() as f32 * state.track_height;

	state.scroll.x = state.scroll.x.max(0.0);
	state.scroll.y = state
		.scroll
		.y
		.clamp(0.0, (content_height - grid.height()).max(0.0));
}

fn playhead_step(studio: &Studio<'_>) -> Option<f32> {
	if studio.status.sample_rate <= 0.0 || (!studio.status.playing && studio.status.playhead_frames == 0) {
		return None;
	}

	let step = (studio.status.playhead_frames as f64 / step_frames(studio)) as f32;
	let loop_steps = studio.project.loop_steps() as f32;

	Some(if loop_steps > 0.0 { step % loop_steps } else { step })
}

fn step_frames(studio: &Studio<'_>) -> f64 {
	frames_per_beat(studio.status.sample_rate, studio.project.tempo_bpm())
		/ f64::from(studio.project.steps_per_beat())
}

fn follow_playhead(studio: &Studio<'_>, state: &mut PlaylistState, grid: Rect) {
	if !state.follow || !studio.status.playing || state.drag.is_some() {
		return;
	}

	let Some(step) = playhead_step(studio) else {
		return;
	};

	let x = step * state.step_width - state.scroll.x;

	if x < 0.0 || x > grid.width() * FOLLOW_MARGIN {
		state.scroll.x = (step * state.step_width - grid.width() * FOLLOW_RESTART).max(0.0);
	}
}

fn paint_grid(painter: &egui::Painter, geometry: &Geometry, project: &Project, theme: &Theme) {
	let grid = geometry.grid;
	let steps_per_bar = project.steps_per_bar().max(1);
	let steps_per_beat = project.steps_per_beat().max(1);
	let first = geometry.step_at(grid.left()).floor() as u32;
	let last = geometry.step_at(grid.right()).ceil() as u32 + 1;
	let grid_painter = painter.with_clip_rect(grid);

	for track in 0..project.playlist().tracks.len() {
		let top = geometry.y_of(track);

		if top > grid.bottom() || top + geometry.track_height < grid.top() {
			continue;
		}

		let row = Rect::from_min_max(
			pos2(grid.left(), top),
			pos2(grid.right(), top + geometry.track_height),
		);
		grid_painter.rect_filled(row, CornerRadius::ZERO, theme.stripe);
		grid_painter.line_segment(
			[pos2(grid.left(), row.bottom()), pos2(grid.right(), row.bottom())],
			Stroke::new(1.0, theme.background),
		);
	}

	for bar in first / steps_per_bar..=last / steps_per_bar {
		if bar % 2 == 1 {
			let left = geometry.x_of((bar * steps_per_bar) as f32);
			let right = geometry.x_of(((bar + 1) * steps_per_bar) as f32);

			grid_painter.rect_filled(
				Rect::from_min_max(pos2(left, grid.top()), pos2(right, grid.bottom())),
				CornerRadius::ZERO,
				Color32::from_white_alpha(5),
			);
		}
	}

	for step in first..last {
		let (alpha, visible) = if step % steps_per_bar == 0 {
			(55, true)
		} else if step % steps_per_beat == 0 {
			(22, geometry.step_width * steps_per_beat as f32 > 6.0)
		} else {
			(10, geometry.step_width > 8.0)
		};

		if visible {
			let x = geometry.x_of(step as f32);
			grid_painter.line_segment(
				[pos2(x, grid.top()), pos2(x, grid.bottom())],
				Stroke::new(1.0, Color32::from_white_alpha(alpha)),
			);
		}
	}
}

fn paint_clips(
	painter: &egui::Painter,
	geometry: &Geometry,
	studio: &Studio<'_>,
	selected: &BTreeSet<usize>,
) {
	let project = &*studio.project;
	let theme = studio.theme;
	let grid_painter = painter.with_clip_rect(geometry.grid);

	for (index, clip) in project.playlist().clips.iter().enumerate() {
		let rect = geometry.clip_rect(clip);

		if !rect.intersects(geometry.grid) {
			continue;
		}

		let color = source_color(theme, project, clip.source);
		let muted = project.playlist().is_track_muted(clip.track);
		let body_mix = if muted { CLIP_BODY_MIX * 0.4 } else { CLIP_BODY_MIX };
		let body = theme.background.lerp_to_gamma(color, body_mix);
		let title_color = theme
			.background
			.lerp_to_gamma(color, if muted { 0.4 } else { CLIP_TITLE_MIX });
		let title = Rect::from_min_max(rect.min, pos2(rect.right(), rect.top() + CLIP_TITLE_HEIGHT));
		let is_selected = selected.contains(&index);

		grid_painter.rect_filled(rect, CornerRadius::same(2), body);
		grid_painter.rect_filled(
			title,
			CornerRadius {
				nw: 2,
				ne: 2,
				sw: 0,
				se: 0,
			},
			title_color,
		);
		grid_painter.rect_stroke(
			rect,
			CornerRadius::same(2),
			if is_selected {
				Stroke::new(2.0, Color32::WHITE)
			} else {
				Stroke::new(1.0, Color32::from_black_alpha(120))
			},
			StrokeKind::Inside,
		);

		let icon = Rect::from_min_size(title.left_top() + vec2(4.0, 4.0), vec2(6.0, 6.0));
		grid_painter.rect_filled(icon, CornerRadius::same(1), Color32::from_white_alpha(200));
		grid_painter.text(
			pos2(icon.right() + 4.0, title.center().y),
			Align2::LEFT_CENTER,
			project.source_name(clip.source),
			FontId::proportional(LABEL_FONT),
			Color32::WHITE,
		);

		let content = Rect::from_min_max(
			pos2(rect.left() + 3.0, title.bottom() + 3.0),
			pos2(rect.right() - 3.0, rect.bottom() - 4.0),
		);
		let preview = Color32::from_white_alpha(if muted { 70 } else { 215 });

		match clip.source {
			ClipSource::Pattern(pattern) => {
				paint_pattern_preview(&grid_painter, geometry, project, pattern, clip, content, preview)
			}
			ClipSource::Audio(slot) => paint_audio_preview(&grid_painter, project, slot, content, preview),
		}
	}
}

fn paint_pattern_preview(
	painter: &egui::Painter,
	geometry: &Geometry,
	project: &Project,
	index: usize,
	clip: &PlaylistClip,
	content: Rect,
	color: Color32,
) {
	let Some(pattern) = project.patterns().get(index) else {
		return;
	};

	let notes: Vec<_> = pattern.notes.values().flatten().collect();
	let (low, high) = notes.iter().fold((u8::MAX, u8::MIN), |(low, high), note| {
		(low.min(note.key), high.max(note.key))
	});
	let range = f32::from(high.saturating_sub(low).max(1));
	let mut offset = 0;

	while offset < clip.length {
		for note in &notes {
			let start = offset + note.start;

			if start >= clip.length || note.start >= pattern.steps {
				continue;
			}

			let length = note.length.max(1).min(clip.length - start);
			let y = if high > low {
				content.bottom() - (f32::from(note.key - low) / range) * content.height()
			} else {
				content.center().y
			};
			let left = geometry.x_of((clip.start + start) as f32) + 1.0;
			let right = geometry.x_of((clip.start + start + length) as f32) - 1.0;

			painter.line_segment(
				[pos2(left, y), pos2(right.max(left + 2.0), y)],
				Stroke::new(2.0, color),
			);
		}

		offset += pattern.steps.max(1);
	}
}

fn paint_audio_preview(
	painter: &egui::Painter,
	project: &Project,
	slot: usize,
	content: Rect,
	color: Color32,
) {
	let Some(clip) = project
		.index_of_slot(slot)
		.and_then(|index| project.channel(index))
		.and_then(|channel| channel.sample.as_ref())
	else {
		return;
	};

	if clip.is_empty() || content.width() < 1.0 {
		return;
	}

	let center = content.center().y;
	let half = content.height() / 2.0;
	let columns = content.width() as usize;
	let frames_per_column = (clip.len() as f32 / columns as f32).max(1.0);

	for column in 0..columns {
		let start = (column as f32 * frames_per_column) as usize;
		let end = (((column + 1) as f32 * frames_per_column) as usize).min(clip.len());
		let stride = ((end - start.min(end)) / PREVIEW_SAMPLES_PER_COLUMN).max(1);
		let peak = (start..end)
			.step_by(stride)
			.map(|frame| {
				let (left, right) = clip.frame(frame);
				left.abs().max(right.abs())
			})
			.fold(0.0f32, f32::max)
			.min(1.0);
		let x = content.left() + column as f32 + 0.5;

		painter.line_segment(
			[pos2(x, center - peak * half), pos2(x, center + peak * half)],
			Stroke::new(1.0, color),
		);
	}
}

fn paint_playhead(painter: &egui::Painter, geometry: &Geometry, studio: &Studio<'_>) {
	let Some(step) = playhead_step(studio) else {
		return;
	};

	let x = geometry.x_of(step);

	if x < geometry.grid.left() || x > geometry.grid.right() {
		return;
	}

	let color = studio.theme.song_playhead;
	let top = geometry.ruler.top();

	painter.line_segment(
		[pos2(x, top), pos2(x, geometry.area.bottom())],
		Stroke::new(2.0, color),
	);
	painter.line_segment(
		[
			pos2(x + 2.0, geometry.grid.top()),
			pos2(x + 2.0, geometry.area.bottom()),
		],
		Stroke::new(3.0, color.gamma_multiply(0.25)),
	);
	painter.add(egui::Shape::convex_polygon(
		vec![
			pos2(x - 7.0, top + 3.0),
			pos2(x + 7.0, top + 3.0),
			pos2(x, top + 15.0),
		],
		color,
		Stroke::NONE,
	));
}

fn paint_ruler(ui: &Ui, painter: &egui::Painter, geometry: &Geometry, project: &Project) {
	let ruler = geometry.ruler;
	let steps_per_bar = project.steps_per_bar().max(1);
	let bar_width = geometry.step_width * steps_per_bar as f32;
	let label_every = (40.0 / bar_width).ceil().max(1.0) as u32;
	let first_bar = (geometry.step_at(ruler.left()) / steps_per_bar as f32).floor() as u32;
	let last_bar = (geometry.step_at(ruler.right()) / steps_per_bar as f32).ceil() as u32 + 1;
	let ruler_painter = painter.with_clip_rect(ruler);

	ruler_painter.rect_filled(ruler, CornerRadius::ZERO, ui.visuals().window_fill);

	for bar in first_bar..last_bar {
		let x = geometry.x_of((bar * steps_per_bar) as f32);

		ruler_painter.line_segment(
			[pos2(x, ruler.bottom() - 7.0), pos2(x, ruler.bottom())],
			Stroke::new(1.0, ui.visuals().text_color()),
		);

		if bar % label_every == 0 {
			ruler_painter.text(
				pos2(x + 3.0, ruler.center().y),
				Align2::LEFT_CENTER,
				(bar + 1).to_string(),
				FontId::monospace(LABEL_FONT),
				ui.visuals().text_color(),
			);
		}
	}
}

fn paint_headers(ui: &Ui, painter: &egui::Painter, geometry: &Geometry, studio: &Studio<'_>) {
	let headers = Rect::from_min_max(
		pos2(geometry.area.left(), geometry.grid.top()),
		pos2(geometry.grid.left(), geometry.area.bottom()),
	);
	let corner = Rect::from_min_max(geometry.area.min, pos2(geometry.grid.left(), geometry.grid.top()));
	let header_painter = painter.with_clip_rect(headers);

	let pointer = ui.ctx().pointer_hover_pos();
	let pressed = ui.input(|input| input.pointer.primary_down());

	painter.rect_filled(corner, CornerRadius::ZERO, KEYBED);
	header_painter.rect_filled(headers, CornerRadius::ZERO, KEYBED);

	for (index, track) in studio.project.playlist().tracks.iter().enumerate() {
		let top = geometry.y_of(index);
		let row = Rect::from_min_max(
			pos2(headers.left(), top),
			pos2(headers.right(), top + geometry.track_height),
		);

		if !row.intersects(headers) {
			continue;
		}

		let hovered = pointer.is_some_and(|pointer| row.contains(pointer));
		let state = KeyState {
			muted: track.muted,
			hovered,
			pressed: hovered && pressed,
		};
		let key = paint_key(&header_painter, row, state);
		let swatch = Rect::from_center_size(
			pos2(key.left() + 14.0, key.center().y),
			vec2(SWATCH_SIZE, SWATCH_SIZE),
		);
		let swatch_color = studio.theme.palette_color(track.color);

		header_painter.rect_filled(
			swatch,
			CornerRadius::same(2),
			if track.muted {
				swatch_color.gamma_multiply(0.4)
			} else {
				swatch_color
			},
		);
		header_painter.rect_stroke(
			swatch,
			CornerRadius::same(2),
			Stroke::new(1.0, Color32::from_black_alpha(70)),
			StrokeKind::Inside,
		);
		header_painter.text(
			pos2(swatch.right() + 8.0, key.center().y),
			Align2::LEFT_CENTER,
			&track.name,
			FontId::proportional(12.5),
			if track.muted { KEY_TEXT_MUTED } else { KEY_TEXT },
		);

		paint_mute_led(&header_painter, mute_led_rect(key), !track.muted);
	}
}

#[derive(Clone, Copy, Debug)]
struct KeyState {
	muted: bool,
	hovered: bool,
	pressed: bool,
}

fn paint_key(painter: &egui::Painter, row: Rect, state: KeyState) -> Rect {
	let key = key_rect(row, state.pressed);
	let (top, bottom, lip) = if state.muted {
		(EBONY_TOP, EBONY_BOTTOM, EBONY_LIP)
	} else {
		(IVORY_TOP, IVORY_BOTTOM, IVORY_LIP)
	};
	let light = if state.hovered && !state.pressed {
		KEY_HOVER_LIGHT
	} else {
		0.0
	};
	let top = top.lerp_to_gamma(Color32::WHITE, light);
	let bottom = bottom.lerp_to_gamma(Color32::WHITE, light * 0.5);
	let lip_rect = Rect::from_min_max(pos2(key.right() - KEY_LIP_WIDTH, key.top()), key.max);
	let body = Rect::from_min_max(key.min, pos2(lip_rect.left(), key.bottom()));

	painter.add(
		egui::epaint::RectShape::filled(
			key.translate(vec2(1.0, 1.5)),
			CornerRadius::same(KEY_RADIUS),
			Color32::from_black_alpha(150),
		)
		.with_blur_width(3.0),
	);
	painter.rect_filled(lip_rect, rounded_end(), lip);
	painter.add(vertical_gradient(body, top, bottom));
	painter.hline(
		body.x_range(),
		body.top() + 0.5,
		Stroke::new(1.0, Color32::from_white_alpha(if state.muted { 18 } else { 140 })),
	);
	painter.vline(
		lip_rect.left(),
		key.y_range(),
		Stroke::new(1.0, Color32::from_black_alpha(60)),
	);

	key
}

fn key_rect(row: Rect, pressed: bool) -> Rect {
	let sink = if pressed { KEY_PRESS_DEPTH } else { 0.0 };

	Rect::from_min_max(
		pos2(row.left(), row.top() + KEY_GAP * 0.5),
		pos2(row.right() - KEY_GAP - sink, row.bottom() - KEY_GAP * 0.5),
	)
}

fn rounded_end() -> CornerRadius {
	CornerRadius {
		nw: 0,
		sw: 0,
		ne: KEY_RADIUS,
		se: KEY_RADIUS,
	}
}

fn vertical_gradient(rect: Rect, top: Color32, bottom: Color32) -> egui::Shape {
	let mut mesh = egui::Mesh::default();

	mesh.colored_vertex(rect.left_top(), top);
	mesh.colored_vertex(rect.right_top(), top);
	mesh.colored_vertex(rect.right_bottom(), bottom);
	mesh.colored_vertex(rect.left_bottom(), bottom);
	mesh.add_triangle(0, 1, 2);
	mesh.add_triangle(0, 2, 3);

	egui::Shape::mesh(mesh)
}

fn paint_mute_led(painter: &egui::Painter, led: Rect, active: bool) {
	let center = led.center();
	let radius = led.width() * 0.5;

	painter.circle_filled(center, radius, LED_HOUSING);
	painter.circle_stroke(center, radius, Stroke::new(1.0, Color32::from_black_alpha(90)));

	if active {
		painter.circle_filled(center, radius + 2.5, LED_ON.gamma_multiply(0.25));
		painter.circle_filled(center, radius - 1.5, LED_ON);
		painter.circle_filled(center + vec2(-1.0, -1.0), 1.2, Color32::from_white_alpha(200));
	} else {
		painter.circle_filled(center, radius - 1.5, LED_OFF);
	}
}

fn mute_led_rect(key: Rect) -> Rect {
	Rect::from_center_size(
		pos2(key.right() - KEY_LIP_WIDTH - 14.0, key.center().y),
		vec2(MUTE_LED_SIZE, MUTE_LED_SIZE),
	)
}

fn snapped(step: f32, snap: u32) -> u32 {
	let snap = snap.max(1) as f32;

	((step / snap).floor() * snap).max(0.0) as u32
}

fn handle_pointer(
	ui: &Ui,
	response: &egui::Response,
	geometry: &Geometry,
	studio: &mut Studio<'_>,
	state: &mut PlaylistState,
) {
	let Some(pointer) = response.interact_pointer_pos().or_else(|| response.hover_pos()) else {
		return;
	};

	let snap = state.snap.steps(studio.project);
	let in_grid = geometry.grid.contains(pointer);
	let in_ruler = geometry.ruler.contains(pointer);
	let in_headers = pointer.x < geometry.grid.left() && pointer.y >= geometry.grid.top();
	let hovered_clip = in_grid
		.then(|| clip_under(studio.project, geometry, pointer))
		.flatten();

	if let Some((_, near_edge)) = hovered_clip
		&& state.drag.is_none()
	{
		ui.ctx().set_cursor_icon(if near_edge {
			CursorIcon::ResizeHorizontal
		} else {
			CursorIcon::Grab
		});
	}

	if response.secondary_clicked() {
		state.menu = if in_headers {
			Some(MenuTarget::Track(geometry.track_at(pointer.y)))
		} else if let Some((index, _)) = hovered_clip {
			state.focus(index);
			Some(MenuTarget::Clip(index))
		} else if in_grid {
			Some(MenuTarget::Empty {
				track: geometry.track_at(pointer.y),
				step: snapped(geometry.step_at(pointer.x), snap),
			})
		} else {
			None
		};

		return;
	}

	if response.double_clicked() {
		if let Some((index, _)) = hovered_clip {
			open_source(studio, index);
		} else if in_grid
			&& state.tool == Tool::Select
			&& let Some(source) = state.brush
		{
			let track = geometry.track_at(pointer.y);
			let start = snapped(geometry.step_at(pointer.x), snap);

			if let Some(clip) = studio.project.add_clip(track, start, source, studio.commands) {
				state.select_only(clip);
			}
		}

		state.drag = None;
		state.marquee = None;

		return;
	}

	if response.clicked() && in_headers {
		let track = geometry.track_at(pointer.y);
		let top = geometry.y_of(track);
		let row = Rect::from_min_max(
			pos2(geometry.area.left(), top),
			pos2(geometry.grid.left(), top + geometry.track_height),
		);

		if mute_led_rect(key_rect(row, false)).expand(4.0).contains(pointer)
			&& let Some(muted) = studio
				.project
				.playlist()
				.tracks
				.get(track)
				.map(|track| track.muted)
		{
			studio.project.set_track_muted(track, !muted, studio.commands);
		}

		return;
	}

	let pressed = response.drag_started_by(PointerButton::Primary)
		|| (response.clicked_by(PointerButton::Primary) && state.drag.is_none());

	if pressed {
		state.drag = start_drag(
			geometry,
			studio,
			state,
			pointer,
			in_grid,
			in_ruler,
			hovered_clip,
			snap,
			ui.input(|input| input.modifiers.shift),
		);
	}

	if response.dragged_by(PointerButton::Primary) || response.clicked_by(PointerButton::Primary) {
		continue_drag(geometry, studio, state, pointer, snap);
	}

	if response.drag_stopped() || response.clicked() {
		state.drag = None;
		state.marquee = None;
	}
}

#[allow(clippy::too_many_arguments)]
fn start_drag(
	geometry: &Geometry,
	studio: &mut Studio<'_>,
	state: &mut PlaylistState,
	pointer: Pos2,
	in_grid: bool,
	in_ruler: bool,
	hovered_clip: Option<(usize, bool)>,
	snap: u32,
	additive: bool,
) -> Option<Drag> {
	if in_ruler {
		return Some(Drag::Seek);
	}

	if !in_grid {
		return None;
	}

	if let Some((index, near_edge)) = hovered_clip {
		let clip = studio.project.playlist().clips[index];
		state.brush = Some(clip.source);

		if additive {
			state.selected.insert(index);
		} else {
			state.focus(index);
		}

		return Some(if near_edge {
			Drag::Resize { clip: index }
		} else {
			Drag::Move {
				clip: index,
				grab_steps: geometry.step_at(pointer.x) - clip.start as f32,
			}
		});
	}

	if state.tool == Tool::Select {
		if !additive {
			state.selected.clear();
		}

		return Some(Drag::Marquee { origin: pointer });
	}

	let source = state.brush?;
	let track = geometry.track_at(pointer.y);
	let start = snapped(geometry.step_at(pointer.x), snap);
	let clip = studio.project.add_clip(track, start, source, studio.commands)?;

	state.select_only(clip);

	Some(Drag::Move {
		clip,
		grab_steps: geometry.step_at(pointer.x) - start as f32,
	})
}

fn continue_drag(
	geometry: &Geometry,
	studio: &mut Studio<'_>,
	state: &mut PlaylistState,
	pointer: Pos2,
	snap: u32,
) {
	match state.drag {
		Some(Drag::Seek) => {
			let step = geometry.step_at(pointer.x).floor().max(0.0);
			let frames = (f64::from(step) * step_frames(studio)) as u64;

			if studio.project.mode() != PlayMode::Song {
				studio.project.set_mode(PlayMode::Song, studio.commands);
			}

			studio.commands.push(EngineCommand::Seek(frames));
		}
		Some(Drag::Move { clip, grab_steps }) => {
			let Some(current) = studio.project.playlist().clips.get(clip).copied() else {
				return;
			};

			let start = snapped(geometry.step_at(pointer.x) - grab_steps + snap as f32 / 2.0, snap);
			let track = geometry
				.track_at(pointer.y)
				.min(studio.project.playlist().tracks.len().saturating_sub(1));

			if start != current.start || track != current.track {
				let shift_steps = i64::from(start) - i64::from(current.start);
				let shift_tracks = track as i64 - current.track as i64;
				let last_track = studio.project.playlist().tracks.len().saturating_sub(1) as i64;
				let others: Vec<(usize, PlaylistClip)> = state
					.selected
					.iter()
					.filter(|other| **other != clip)
					.filter_map(|other| {
						studio
							.project
							.playlist()
							.clips
							.get(*other)
							.map(|found| (*other, *found))
					})
					.collect();

				studio.project.move_clip(clip, track, start, studio.commands);

				for (other, placed) in others {
					let moved_start = (i64::from(placed.start) + shift_steps).max(0) as u32;
					let moved_track = (placed.track as i64 + shift_tracks).clamp(0, last_track) as usize;

					studio
						.project
						.move_clip(other, moved_track, moved_start, studio.commands);
				}
			}
		}
		Some(Drag::Marquee { origin }) => {
			let area = Rect::from_two_pos(origin, pointer);

			state.marquee = Some(area);
			state.selected = studio
				.project
				.playlist()
				.clips
				.iter()
				.enumerate()
				.filter(|(_, clip)| geometry.clip_rect(clip).intersects(area))
				.map(|(index, _)| index)
				.collect();
		}
		Some(Drag::Resize { clip }) => {
			let Some(current) = studio.project.playlist().clips.get(clip).copied() else {
				return;
			};

			let end = snapped(geometry.step_at(pointer.x) + snap as f32 / 2.0, snap);
			let length = end.saturating_sub(current.start).max(snap.max(1));

			if length != current.length {
				studio.project.resize_clip(clip, length, studio.commands);
			}
		}
		None => {}
	}
}

fn clip_under(project: &Project, geometry: &Geometry, pointer: Pos2) -> Option<(usize, bool)> {
	project
		.playlist()
		.clips
		.iter()
		.enumerate()
		.rev()
		.find(|(_, clip)| geometry.clip_rect(clip).contains(pointer))
		.map(|(index, clip)| {
			(
				index,
				pointer.x >= geometry.clip_rect(clip).right() - RESIZE_HANDLE,
			)
		})
}

fn open_source(studio: &mut Studio<'_>, index: usize) {
	let Some(clip) = studio.project.playlist().clips.get(index).copied() else {
		return;
	};

	match clip.source {
		ClipSource::Pattern(pattern) => {
			studio.actions.push(UiAction::SelectPattern(pattern));
			studio.actions.push(UiAction::ShowTab(CenterTab::ChannelRack));
		}
		ClipSource::Audio(slot) => {
			if let Some(channel) = studio
				.project
				.index_of_slot(slot)
				.and_then(|channel| studio.project.channel(channel))
				&& let Some(sample) = &channel.sample
			{
				studio.actions.push(UiAction::EditClip {
					clip: sample.clone(),
					name: channel.name.clone(),
				});
			}
		}
	}
}

fn delete_selected(studio: &mut Studio<'_>, state: &mut PlaylistState) {
	for index in std::mem::take(&mut state.selected).into_iter().rev() {
		studio.project.remove_clip(index, studio.commands);
	}
}

fn handle_delete_key(ui: &Ui, studio: &mut Studio<'_>, state: &mut PlaylistState) {
	if ui.ctx().egui_wants_keyboard_input() || state.selected.is_empty() {
		return;
	}

	if ui.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Delete)) {
		delete_selected(studio, state);
	}
}

fn context_menu(response: &egui::Response, studio: &mut Studio<'_>, state: &mut PlaylistState) {
	response.context_menu(|ui| match state.menu {
		Some(MenuTarget::Clip(index)) => clip_menu(ui, studio, state, index),
		Some(MenuTarget::Track(track)) => track_menu(ui, studio, track),
		Some(MenuTarget::Empty { track, step }) => empty_menu(ui, studio, state, track, step),
		None => {
			ui.close();
		}
	});
}

fn clip_menu(ui: &mut Ui, studio: &mut Studio<'_>, state: &mut PlaylistState, index: usize) {
	let Some(clip) = studio.project.playlist().clips.get(index).copied() else {
		ui.close();

		return;
	};

	ui.label(RichText::new(studio.project.source_name(clip.source)).strong());
	ui.separator();

	let open_label = match clip.source {
		ClipSource::Pattern(_) => "Open pattern in channel rack",
		ClipSource::Audio(_) => "Edit sound in sound editor",
	};

	if ui.button(open_label).clicked() {
		open_source(studio, index);
		ui.close();
	}

	if ui.button("Duplicate").clicked() {
		if let Some(copy) = studio
			.project
			.add_clip(clip.track, clip.end(), clip.source, studio.commands)
		{
			studio.project.resize_clip(copy, clip.length, studio.commands);
			state.select_only(copy);
		}

		ui.close();
	}

	ui.menu_button("Length", |ui| {
		let source_length = studio.project.source_length(clip.source);
		let bar = studio.project.steps_per_bar();

		for (label, length) in [
			("Original", source_length),
			("1 bar", bar),
			("2 bars", bar * 2),
			("4 bars", bar * 4),
			("8 bars", bar * 8),
			("Half", (clip.length / 2).max(1)),
			("Double", clip.length * 2),
		] {
			if ui.button(label).clicked() {
				studio.project.resize_clip(index, length, studio.commands);
				ui.close();
			}
		}
	});

	let muted = studio.project.playlist().is_track_muted(clip.track);

	if ui
		.button(if muted { "Unmute track" } else { "Mute track" })
		.clicked()
	{
		studio
			.project
			.set_track_muted(clip.track, !muted, studio.commands);
		ui.close();
	}

	ui.separator();

	if ui.add(egui::Button::new("Delete").shortcut_text("Del")).clicked() {
		state.focus(index);
		delete_selected(studio, state);
		ui.close();
	}
}

fn track_menu(ui: &mut Ui, studio: &mut Studio<'_>, track: usize) {
	let Some(entry) = studio.project.playlist().tracks.get(track).cloned() else {
		ui.close();

		return;
	};

	ui.label("Track name");

	let mut name = entry.name.clone();
	if ui
		.add(TextEdit::singleline(&mut name).desired_width(160.0))
		.changed()
	{
		studio.project.rename_track(track, name);
	}

	if ui.button(if entry.muted { "Unmute" } else { "Mute" }).clicked() {
		studio
			.project
			.set_track_muted(track, !entry.muted, studio.commands);
		ui.close();
	}

	if ui.button("Delete all clips on this track").clicked() {
		while let Some(index) = studio
			.project
			.playlist()
			.clips
			.iter()
			.position(|clip| clip.track == track)
		{
			studio.project.remove_clip(index, studio.commands);
		}

		ui.close();
	}
}

fn empty_menu(ui: &mut Ui, studio: &mut Studio<'_>, state: &mut PlaylistState, track: usize, step: u32) {
	let Some(source) = state.brush else {
		ui.label(RichText::new("Pick a pattern or audio clip on the left").weak());

		return;
	};

	if ui
		.button(format!("Add “{}” here", studio.project.source_name(source)))
		.clicked()
	{
		state.selected = studio
			.project
			.add_clip(track, step, source, studio.commands)
			.into_iter()
			.collect();
		ui.close();
	}

	if ui.button("Jump here").clicked() {
		let frames = (f64::from(step) * step_frames(studio)) as u64;

		if studio.project.mode() != PlayMode::Song {
			studio.project.set_mode(PlayMode::Song, studio.commands);
		}

		studio.commands.push(EngineCommand::Seek(frames));
		ui.close();
	}
}

fn overview_steps(project: &Project, state: &PlaylistState, grid: Rect) -> f32 {
	let bar = project.steps_per_bar().max(1);
	let song = project.playlist().song_steps() + bar * OVERVIEW_PADDING_BARS;
	let visible_end = (state.scroll.x + grid.width()) / state.step_width;

	(song.max(bar * OVERVIEW_MIN_BARS) as f32).max(visible_end)
}

fn handle_overview(
	response: &egui::Response,
	studio: &Studio<'_>,
	state: &mut PlaylistState,
	overview: Rect,
	grid: Rect,
) {
	if !(response.dragged() || response.clicked()) {
		return;
	}

	let Some(pointer) = response.interact_pointer_pos() else {
		return;
	};

	let total = overview_steps(studio.project, state, grid);
	let step = (pointer.x - overview.left()) / overview.width() * total;
	let visible_steps = grid.width() / state.step_width;

	state.follow = false;
	state.scroll.x = ((step - visible_steps / 2.0) * state.step_width).max(0.0);
}

fn paint_overview(
	ui: &Ui,
	painter: &egui::Painter,
	geometry: &Geometry,
	studio: &Studio<'_>,
	state: &PlaylistState,
) {
	let overview = geometry.overview;
	let project = &*studio.project;
	let theme = studio.theme;
	let total = overview_steps(project, state, geometry.grid);
	let x_of = |step: f32| overview.left() + step / total * overview.width();
	let tracks = project.playlist().tracks.len().max(1) as f32;
	let row_height = (overview.height() - 4.0) / tracks;
	let overview_painter = painter.with_clip_rect(overview);

	overview_painter.rect_filled(overview, CornerRadius::ZERO, theme.background);

	for clip in &project.playlist().clips {
		let top = overview.top() + 2.0 + clip.track as f32 * row_height;
		let rect = Rect::from_min_max(
			pos2(x_of(clip.start as f32), top),
			pos2(
				x_of(clip.end() as f32).max(x_of(clip.start as f32) + 1.0),
				top + row_height.max(1.0),
			),
		);

		overview_painter.rect_filled(
			rect,
			CornerRadius::ZERO,
			source_color(theme, project, clip.source).gamma_multiply(0.8),
		);
	}

	let visible = Rect::from_min_max(
		pos2(
			x_of(geometry.scroll.x / geometry.step_width),
			overview.top() + 1.0,
		),
		pos2(
			x_of((geometry.scroll.x + geometry.grid.width()) / geometry.step_width),
			overview.bottom() - 1.0,
		),
	);

	overview_painter.rect_filled(visible, CornerRadius::same(2), Color32::from_white_alpha(28));
	overview_painter.rect_stroke(
		visible,
		CornerRadius::same(2),
		Stroke::new(1.0, Color32::from_white_alpha(110)),
		StrokeKind::Inside,
	);

	if let Some(step) = playhead_step(studio) {
		let x = x_of(step);

		overview_painter.line_segment(
			[pos2(x, overview.top()), pos2(x, overview.bottom())],
			Stroke::new(2.0, theme.song_playhead),
		);
	}

	painter.line_segment(
		[
			pos2(overview.left(), overview.bottom()),
			pos2(overview.right(), overview.bottom()),
		],
		Stroke::new(1.0, ui.visuals().window_stroke.color),
	);
}
