use std::collections::BTreeSet;

use eframe::egui::{
	self, Align2, Color32, CornerRadius, CursorIcon, FontId, Key, Modifiers, PointerButton, Pos2, Rect,
	RichText, Sense, Stroke, StrokeKind, Ui, pos2, vec2,
};

use super::{Studio, Theme, tabs};
use crate::dsp::units::{NoteName, SEMITONES_PER_OCTAVE};
use crate::engine::{EngineCommand, Note, frames_per_beat};
use crate::project::PlayMode;

const NOTE_LENGTHS: [u32; 6] = [1, 2, 3, 4, 8, 16];
const KEY_WIDTH: f32 = 64.0;
const BLACK_KEY_SHARE: f32 = 0.62;
const RULER_HEIGHT: f32 = 22.0;
const VELOCITY_HEIGHT: f32 = 96.0;
const LANE_GAP: f32 = 8.0;
const RESIZE_HANDLE: f32 = 6.0;
const MIN_STEP_WIDTH: f32 = 8.0;
const MAX_STEP_WIDTH: f32 = 96.0;
const ZOOM_FACTOR: f32 = 1.12;
const NOTE_RADIUS: u8 = 3;
const NOTE_LABEL_MIN_WIDTH: f32 = 30.0;
const KEY_LABEL_FONT: f32 = 10.0;
const NOTE_LABEL_FONT: f32 = 10.0;
const RULER_FONT: f32 = 11.0;
const VELOCITY_HEAD: f32 = 3.5;
const MIDDLE_KEY: u8 = 60;
const PLAYHEAD_MARK: f32 = 6.0;
const KEYBED: Color32 = Color32::from_rgb(0x0E, 0x10, 0x15);
const IVORY: Color32 = Color32::from_rgb(0xE8, 0xEA, 0xEF);
const IVORY_SHADE: Color32 = Color32::from_rgb(0xC9, 0xCD, 0xD6);
const EBONY: Color32 = Color32::from_rgb(0x1B, 0x1E, 0x25);
const EBONY_SHINE: Color32 = Color32::from_rgb(0x34, 0x38, 0x43);
const KEY_TEXT: Color32 = Color32::from_rgb(0x4A, 0x50, 0x5C);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Tool {
	#[default]
	Select,
	Draw,
	Erase,
}

impl Tool {
	const ALL: [(Self, &'static str, &'static str); 3] = [
		(
			Self::Select,
			"Select",
			"Click to select, drag on empty space to select several notes, double-click to add",
		),
		(Self::Draw, "Draw", "Click to add notes, drag to place them"),
		(Self::Erase, "Erase", "Click or drag over notes to delete them"),
	];
}

#[derive(Clone, Debug, PartialEq)]
enum Drag {
	Move {
		grab_step: i64,
		grab_key: i32,
		origin: Vec<Note>,
	},
	Resize {
		grab_step: i64,
		origin: Vec<Note>,
	},
	Marquee {
		origin: Pos2,
		base: BTreeSet<usize>,
	},
	Erase,
	Velocity,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PianoRollState {
	pub note_length: u32,
	tool: Tool,
	drag: Option<Drag>,
	preview: Option<u8>,
	selected: BTreeSet<usize>,
	marquee: Option<Rect>,
	step_width: Option<f32>,
	scroll: Option<f32>,
	channel: Option<usize>,
}

impl Default for PianoRollState {
	fn default() -> Self {
		Self {
			note_length: 1,
			tool: Tool::default(),
			drag: None,
			preview: None,
			selected: BTreeSet::new(),
			marquee: None,
			step_width: None,
			scroll: None,
			channel: None,
		}
	}
}

#[derive(Clone, Copy, Debug)]
struct Layout {
	keys: Rect,
	ruler: Rect,
	grid: Rect,
	velocity: Rect,
	lowest: u8,
	highest: u8,
	row_height: f32,
	step_width: f32,
	scroll: f32,
	steps: u32,
	steps_per_beat: u32,
	steps_per_bar: u32,
}

impl Layout {
	fn row_top(&self, key: u8) -> f32 {
		self.grid.top() + f32::from(self.highest - key) * self.row_height - self.scroll
	}

	fn key_at(&self, y: f32) -> u8 {
		let row = ((y - self.grid.top() + self.scroll) / self.row_height)
			.floor()
			.max(0.0) as u32;

		self.highest
			.saturating_sub(row.min(u32::from(self.highest - self.lowest)) as u8)
	}

	fn x_of(&self, step: f32) -> f32 {
		self.grid.left() + step * self.step_width
	}

	fn step_at(&self, x: f32) -> f32 {
		((x - self.grid.left()) / self.step_width).max(0.0)
	}

	fn note_rect(&self, note: &Note) -> Rect {
		Rect::from_min_size(
			pos2(self.x_of(note.start as f32) + 1.0, self.row_top(note.key) + 1.0),
			vec2(
				note.length.max(1) as f32 * self.step_width - 2.0,
				self.row_height - 2.0,
			),
		)
	}

	fn content_height(&self) -> f32 {
		f32::from(self.highest - self.lowest + 1) * self.row_height
	}

	fn max_scroll(&self) -> f32 {
		(self.content_height() - self.grid.height()).max(0.0)
	}
}

pub fn show(ui: &mut Ui, studio: &mut Studio<'_>, state: &mut PianoRollState) {
	let Some(index) = studio.project.selected() else {
		ui.label(RichText::new("Select a channel in the channel rack").weak());

		return;
	};

	if state.channel != Some(index) {
		state.channel = Some(index);
		state.selected.clear();
		state.drag = None;
	}

	header(ui, studio, state, index);
	ui.add_space(8.0);
	editor(ui, studio, state, index);
}

fn header(ui: &mut Ui, studio: &mut Studio<'_>, state: &mut PianoRollState, index: usize) {
	let Some(channel) = studio.project.channel(index) else {
		return;
	};

	let name = channel.name.clone();
	let melodic = channel.kind.is_melodic();
	let theme = studio.theme;

	ui.horizontal(|ui| {
		ui.heading("Piano roll");
		ui.label(RichText::new(name).weak());
		ui.add_space(16.0);

		let mut tool = state.tool;
		let tools = Tool::ALL;

		tabs::segmented(
			ui,
			theme,
			ui.scope_id().with("piano_tool"),
			&tools,
			&mut tool,
			FontId::proportional(12.5),
		);
		state.tool = tool;
		ui.add_space(16.0);
		ui.label(RichText::new("Length").weak());

		let lengths: Vec<(u32, String)> = NOTE_LENGTHS
			.iter()
			.map(|length| (*length, length.to_string()))
			.collect();
		let options: Vec<(u32, &str, &str)> = lengths
			.iter()
			.map(|(length, label)| (*length, label.as_str(), "Length of new notes, in steps"))
			.collect();

		tabs::segmented(
			ui,
			theme,
			ui.scope_id().with("piano_length"),
			&options,
			&mut state.note_length,
			FontId::proportional(12.5),
		);
		ui.add_space(16.0);

		if ui
			.button("Clear")
			.on_hover_text("Delete every note of this channel")
			.clicked()
		{
			studio.project.clear_notes(index, studio.commands);
			state.selected.clear();
		}

		if !melodic {
			ui.label(RichText::new("Drums ignore pitch").weak());
		}
	});
}

fn editor(ui: &mut Ui, studio: &mut Studio<'_>, state: &mut PianoRollState, index: usize) {
	let Some(slot) = studio.project.channel(index).map(|channel| channel.slot) else {
		return;
	};
	let area = ui.available_rect_before_wrap();
	let response = ui.allocate_rect(area, Sense::click_and_drag());
	let layout = layout(area, studio, state);
	let painter = ui.painter_at(area);
	let theme = *studio.theme;
	let notes: Vec<Note> = studio.project.pattern().notes(slot).to_vec();

	state.selected.retain(|selected| *selected < notes.len());

	handle_wheel(ui, &response, state, &layout);

	let layout = self::layout(area, studio, state);

	paint_grid(&painter, &layout);
	paint_notes(&painter, &layout, &theme, &notes, &state.selected);
	paint_keyboard(ui, &painter, &layout, &theme, state.preview);
	paint_ruler(&painter, &layout, &theme);
	paint_velocity(&painter, &layout, &theme, &notes, &state.selected);
	paint_playhead(&painter, &layout, studio);

	if let Some(marquee) = state.marquee {
		painter.rect(
			marquee,
			CornerRadius::same(3),
			theme.accent.gamma_multiply(0.12),
			Stroke::new(1.0, theme.accent.gamma_multiply(0.8)),
			StrokeKind::Inside,
		);
	}

	handle_pointer(ui, &response, studio, state, index, slot, &layout, &notes);
	handle_keys(ui, studio, state, index, &notes, &layout);

	if !ui.input(|input| input.pointer.any_down()) {
		state.drag = None;
		state.marquee = None;
		stop_preview(studio, slot, state);
	}
}

fn layout(area: Rect, studio: &Studio<'_>, state: &mut PianoRollState) -> Layout {
	let settings = &studio.settings.ui;
	let lowest = settings
		.piano_roll_lowest_note
		.min(settings.piano_roll_highest_note);
	let highest = settings.piano_roll_highest_note.max(lowest + 1);
	let steps = studio.project.pattern_steps().max(1);
	let steps_per_beat = studio.project.steps_per_beat().max(1);
	let steps_per_bar = steps_per_beat * studio.settings.engine.beats_per_bar.max(1);
	let keys_left = area.left();
	let grid_left = keys_left + KEY_WIDTH;
	let velocity_top = area.bottom() - VELOCITY_HEIGHT;
	let grid = Rect::from_min_max(
		pos2(grid_left, area.top() + RULER_HEIGHT),
		pos2(area.right(), velocity_top - LANE_GAP),
	);
	let fitted = (grid.width() / steps as f32).clamp(MIN_STEP_WIDTH, MAX_STEP_WIDTH);
	let step_width = *state.step_width.get_or_insert(fitted);
	let mut layout = Layout {
		keys: Rect::from_min_max(pos2(keys_left, grid.top()), pos2(grid_left, grid.bottom())),
		ruler: Rect::from_min_max(pos2(grid_left, area.top()), pos2(area.right(), grid.top())),
		grid,
		velocity: Rect::from_min_max(pos2(grid_left, velocity_top), area.max),
		lowest,
		highest,
		row_height: settings.piano_roll_row_height,
		step_width,
		scroll: 0.0,
		steps,
		steps_per_beat,
		steps_per_bar,
	};
	let centered = f32::from(highest.saturating_sub(MIDDLE_KEY.clamp(lowest, highest))) * layout.row_height
		- grid.height() * 0.5;
	let scroll = state.scroll.get_or_insert(centered);

	*scroll = scroll.clamp(0.0, layout.max_scroll());
	layout.scroll = *scroll;

	layout
}

fn handle_wheel(ui: &Ui, response: &egui::Response, state: &mut PianoRollState, layout: &Layout) {
	if !response.hovered() {
		return;
	}

	let (delta, modifiers) = ui.input(|input| (input.smooth_scroll_delta, input.modifiers));

	if delta == egui::Vec2::ZERO {
		return;
	}

	if modifiers.command {
		let factor = if delta.y > 0.0 {
			ZOOM_FACTOR
		} else {
			1.0 / ZOOM_FACTOR
		};
		let width = (layout.step_width * factor).clamp(MIN_STEP_WIDTH, MAX_STEP_WIDTH);

		state.step_width = Some(width);
	} else {
		let scroll = state.scroll.unwrap_or(0.0) - delta.y;

		state.scroll = Some(scroll.clamp(0.0, layout.max_scroll()));
	}
}

fn paint_grid(painter: &egui::Painter, layout: &Layout) {
	let grid = layout.grid;
	let grid_painter = painter.with_clip_rect(grid);
	let end = layout.x_of(layout.steps as f32).min(grid.right());

	grid_painter.rect_filled(grid, CornerRadius::ZERO, Color32::from_black_alpha(60));

	for key in layout.lowest..=layout.highest {
		let top = layout.row_top(key);
		let row = Rect::from_min_max(pos2(grid.left(), top), pos2(end, top + layout.row_height));

		if !row.intersects(grid) {
			continue;
		}

		let fill = if NoteName(key).is_black_key() {
			Color32::from_black_alpha(70)
		} else {
			Color32::from_white_alpha(5)
		};

		grid_painter.rect_filled(row, CornerRadius::ZERO, fill);
		grid_painter.hline(
			row.x_range(),
			row.bottom() - 0.5,
			Stroke::new(
				1.0,
				Color32::from_black_alpha(if key % SEMITONES_PER_OCTAVE == 0 { 160 } else { 60 }),
			),
		);
	}

	for step in 0..=layout.steps {
		let x = layout.x_of(step as f32);

		if x > grid.right() {
			break;
		}

		let alpha = if step % layout.steps_per_bar == 0 {
			70
		} else if step % layout.steps_per_beat == 0 {
			30
		} else {
			12
		};

		grid_painter.vline(
			x,
			grid.y_range(),
			Stroke::new(1.0, Color32::from_white_alpha(alpha)),
		);
	}

	if end < grid.right() {
		let outside = Rect::from_min_max(pos2(end, grid.top()), grid.max);

		grid_painter.rect_filled(outside, CornerRadius::ZERO, Color32::from_black_alpha(110));
	}
}

fn paint_notes(
	painter: &egui::Painter,
	layout: &Layout,
	theme: &Theme,
	notes: &[Note],
	selected: &BTreeSet<usize>,
) {
	let painter = painter.with_clip_rect(layout.grid);

	for (index, note) in notes.iter().enumerate() {
		if note.key < layout.lowest || note.key > layout.highest {
			continue;
		}

		let rect = layout.note_rect(note);
		let is_selected = selected.contains(&index);
		let strength = 0.55 + 0.45 * note.velocity.clamp(0.0, 1.0);
		let base = theme.background.lerp_to_gamma(theme.note, strength);
		let fill = if is_selected {
			base.lerp_to_gamma(Color32::WHITE, 0.25)
		} else {
			base
		};
		let radius = CornerRadius::same(NOTE_RADIUS);

		painter.rect_filled(
			rect.translate(vec2(0.0, 1.0)),
			radius,
			Color32::from_black_alpha(90),
		);
		painter.rect_filled(rect, radius, fill);
		painter.hline(
			rect.shrink2(vec2(2.0, 0.0)).x_range(),
			rect.top() + 1.0,
			Stroke::new(1.0, Color32::from_white_alpha(70)),
		);

		let outline = if is_selected {
			Stroke::new(1.5, Color32::WHITE)
		} else {
			Stroke::new(1.0, Color32::from_black_alpha(80))
		};

		painter.rect_stroke(rect, radius, outline, StrokeKind::Inside);

		if rect.width() >= NOTE_LABEL_MIN_WIDTH {
			painter.text(
				rect.left_center() + vec2(5.0, 0.0),
				Align2::LEFT_CENTER,
				NoteName(note.key).to_string(),
				FontId::proportional(NOTE_LABEL_FONT),
				theme.background.gamma_multiply(0.9),
			);
		}
	}
}

fn paint_keyboard(ui: &Ui, painter: &egui::Painter, layout: &Layout, theme: &Theme, pressed: Option<u8>) {
	let keys = layout.keys;
	let painter = painter.with_clip_rect(keys);
	let hovered = ui
		.ctx()
		.pointer_hover_pos()
		.filter(|pointer| keys.contains(*pointer))
		.map(|pointer| layout.key_at(pointer.y));

	painter.rect_filled(keys, CornerRadius::ZERO, KEYBED);

	for key in layout.lowest..=layout.highest {
		if NoteName(key).is_black_key() {
			continue;
		}

		let top = layout.row_top(key);
		let row = Rect::from_min_max(
			pos2(keys.left(), top),
			pos2(keys.right() - 1.0, top + layout.row_height),
		);
		let lit = pressed == Some(key);
		let fill = if lit {
			theme.accent
		} else if hovered == Some(key) {
			IVORY.lerp_to_gamma(theme.accent, 0.25)
		} else {
			IVORY
		};

		painter.rect_filled(row, CornerRadius::ZERO, fill);
		painter.hline(row.x_range(), row.bottom() - 0.5, Stroke::new(1.0, IVORY_SHADE));

		if key % SEMITONES_PER_OCTAVE == 0 {
			painter.rect_filled(
				row,
				CornerRadius::ZERO,
				theme.accent.gamma_multiply(if lit { 0.0 } else { 0.18 }),
			);
		}

		painter.text(
			row.right_center() - vec2(5.0, 0.0),
			Align2::RIGHT_CENTER,
			NoteName(key).to_string(),
			FontId::proportional(KEY_LABEL_FONT),
			if key % SEMITONES_PER_OCTAVE == 0 {
				EBONY
			} else {
				KEY_TEXT
			},
		);
	}

	for key in layout.lowest..=layout.highest {
		if !NoteName(key).is_black_key() {
			continue;
		}

		let top = layout.row_top(key);
		let width = KEY_WIDTH * BLACK_KEY_SHARE;
		let row = Rect::from_min_size(pos2(keys.left(), top + 1.0), vec2(width, layout.row_height - 2.0));
		let lit = pressed == Some(key);
		let fill = if lit {
			theme.accent
		} else if hovered == Some(key) {
			EBONY.lerp_to_gamma(theme.accent, 0.35)
		} else {
			EBONY
		};

		painter.rect_filled(
			row.translate(vec2(1.0, 1.0)),
			CornerRadius::same(2),
			Color32::from_black_alpha(120),
		);
		painter.rect_filled(row, CornerRadius::same(2), fill);
		painter.vline(
			row.right() - 3.0,
			row.shrink(2.0).y_range(),
			Stroke::new(1.0, EBONY_SHINE),
		);
	}

	painter.vline(
		keys.right() - 0.5,
		keys.y_range(),
		Stroke::new(1.0, Color32::from_black_alpha(160)),
	);
}

fn paint_ruler(painter: &egui::Painter, layout: &Layout, theme: &Theme) {
	let ruler = layout.ruler;
	let painter = painter.with_clip_rect(ruler);
	let font = FontId::proportional(RULER_FONT);

	painter.rect_filled(ruler, CornerRadius::ZERO, Color32::from_black_alpha(90));

	for step in (0..=layout.steps).filter(|step| step % layout.steps_per_beat == 0) {
		let x = layout.x_of(step as f32);
		let is_bar = step % layout.steps_per_bar == 0;
		let tick = if is_bar {
			ruler.height() * 0.6
		} else {
			ruler.height() * 0.25
		};

		painter.vline(
			x,
			(ruler.bottom() - tick)..=ruler.bottom(),
			Stroke::new(1.0, Color32::from_white_alpha(if is_bar { 120 } else { 50 })),
		);

		if is_bar && step < layout.steps {
			painter.text(
				pos2(x + 4.0, ruler.top() + 3.0),
				Align2::LEFT_TOP,
				(step / layout.steps_per_bar + 1).to_string(),
				font.clone(),
				theme.playhead.gamma_multiply(0.8),
			);
		}
	}

	painter.hline(
		ruler.x_range(),
		ruler.bottom() - 0.5,
		Stroke::new(1.0, Color32::from_black_alpha(160)),
	);
}

fn paint_velocity(
	painter: &egui::Painter,
	layout: &Layout,
	theme: &Theme,
	notes: &[Note],
	selected: &BTreeSet<usize>,
) {
	let lane = layout.velocity;
	let painter = painter.with_clip_rect(lane.expand(VELOCITY_HEAD));

	painter.rect_filled(lane, CornerRadius::same(6), Color32::from_black_alpha(70));
	painter.text(
		pos2(lane.left() - KEY_WIDTH + 8.0, lane.top() + 6.0),
		Align2::LEFT_TOP,
		"Velocity",
		FontId::proportional(RULER_FONT),
		Color32::from_white_alpha(140),
	);

	for fraction in [0.25, 0.5, 0.75] {
		painter.hline(
			lane.x_range(),
			lane.bottom() - lane.height() * fraction,
			Stroke::new(1.0, Color32::from_white_alpha(10)),
		);
	}

	for (index, note) in notes.iter().enumerate() {
		let x = layout.x_of(note.start as f32) + 2.0;

		if x < lane.left() || x > lane.right() {
			continue;
		}

		let top = lane.bottom() - lane.height() * note.velocity.clamp(0.0, 1.0);
		let color = if selected.contains(&index) {
			Color32::WHITE
		} else {
			theme.note
		};

		painter.vline(
			x,
			top..=lane.bottom(),
			Stroke::new(2.0, color.gamma_multiply(0.8)),
		);
		painter.circle_filled(pos2(x, top), VELOCITY_HEAD, color);
	}
}

fn paint_playhead(painter: &egui::Painter, layout: &Layout, studio: &Studio<'_>) {
	let status = studio.status;

	if studio.project.mode() != PlayMode::Pattern
		|| status.sample_rate <= 0.0
		|| (!status.playing && status.playhead_frames == 0)
	{
		return;
	}

	let step_frames =
		frames_per_beat(status.sample_rate, studio.project.tempo_bpm()) / f64::from(layout.steps_per_beat);
	let position = (status.playhead_frames as f64 / step_frames) % f64::from(layout.steps);
	let x = layout.x_of(position as f32);

	if x > layout.grid.right() {
		return;
	}

	let color = studio.theme.song_playhead;
	let top = layout.ruler.bottom();

	painter.vline(
		x,
		layout.ruler.top()..=layout.velocity.bottom(),
		Stroke::new(1.5, color),
	);
	painter.add(egui::Shape::convex_polygon(
		vec![
			pos2(x - PLAYHEAD_MARK, top - PLAYHEAD_MARK),
			pos2(x + PLAYHEAD_MARK, top - PLAYHEAD_MARK),
			pos2(x, top),
		],
		color,
		Stroke::NONE,
	));
}

#[allow(clippy::too_many_arguments)]
fn handle_pointer(
	ui: &Ui,
	response: &egui::Response,
	studio: &mut Studio<'_>,
	state: &mut PianoRollState,
	index: usize,
	slot: usize,
	layout: &Layout,
	notes: &[Note],
) {
	let Some(pointer) = response.interact_pointer_pos().or_else(|| response.hover_pos()) else {
		return;
	};
	let in_grid = layout.grid.contains(pointer);
	let in_keys = layout.keys.contains(pointer);
	let in_velocity = layout.velocity.contains(pointer);
	let step = layout.step_at(pointer.x);
	let key = layout.key_at(pointer.y);
	let hovered = in_grid
		.then(|| {
			notes
				.iter()
				.rposition(|note| layout.note_rect(note).contains(pointer))
		})
		.flatten();
	let near_edge =
		hovered.is_some_and(|note| pointer.x >= layout.note_rect(&notes[note]).right() - RESIZE_HANDLE);
	let shift = ui.input(|input| input.modifiers.shift);

	if state.drag.is_none() && in_grid {
		let icon = match (state.tool, hovered, near_edge) {
			(Tool::Erase, _, _) => CursorIcon::NotAllowed,
			(_, Some(_), true) => CursorIcon::ResizeHorizontal,
			(_, Some(_), false) => CursorIcon::Grab,
			(Tool::Draw, None, _) => CursorIcon::Crosshair,
			(Tool::Select, None, _) => CursorIcon::Default,
		};

		ui.ctx().set_cursor_icon(icon);
	}

	if response.secondary_clicked()
		&& let Some(note) = hovered
	{
		remove_notes(studio, state, index, notes, &BTreeSet::from([note]));

		return;
	}

	if response.double_clicked() && in_grid && hovered.is_none() && state.tool == Tool::Select {
		add_note(studio, state, index, notes, step, key, layout);

		return;
	}

	let pressed =
		response.drag_started_by(PointerButton::Primary) || response.clicked_by(PointerButton::Primary);

	if pressed && state.drag.is_none() {
		state.drag = if in_keys {
			preview(studio, slot, key, state);
			None
		} else if in_velocity {
			Some(Drag::Velocity)
		} else if !in_grid {
			None
		} else if state.tool == Tool::Erase {
			Some(Drag::Erase)
		} else if let Some(note) = hovered {
			if shift {
				state.selected.insert(note);
			} else if !state.selected.contains(&note) {
				state.selected = BTreeSet::from([note]);
			}

			preview(studio, slot, notes[note].key, state);

			Some(if near_edge {
				Drag::Resize {
					grab_step: step.round() as i64,
					origin: notes.to_vec(),
				}
			} else {
				Drag::Move {
					grab_step: step.floor() as i64,
					grab_key: i32::from(key),
					origin: notes.to_vec(),
				}
			})
		} else if state.tool == Tool::Draw {
			add_note(studio, state, index, notes, step, key, layout);

			let updated = studio.project.pattern().notes(slot).to_vec();

			Some(Drag::Move {
				grab_step: step.floor() as i64,
				grab_key: i32::from(key),
				origin: updated,
			})
		} else {
			let base = if shift {
				state.selected.clone()
			} else {
				BTreeSet::new()
			};

			state.selected = base.clone();

			Some(Drag::Marquee {
				origin: pointer,
				base,
			})
		};
	}

	let held = response.dragged_by(PointerButton::Primary) || response.clicked_by(PointerButton::Primary);

	if held && let Some(drag) = state.drag.clone() {
		continue_drag(studio, state, index, slot, layout, notes, drag, pointer);
	}
}

#[allow(clippy::too_many_arguments)]
fn continue_drag(
	studio: &mut Studio<'_>,
	state: &mut PianoRollState,
	index: usize,
	slot: usize,
	layout: &Layout,
	notes: &[Note],
	drag: Drag,
	pointer: Pos2,
) {
	let step = layout.step_at(pointer.x);
	let key = layout.key_at(pointer.y);

	match drag {
		Drag::Move {
			grab_step,
			grab_key,
			origin,
		} => {
			let shift_steps = step.floor() as i64 - grab_step;
			let shift_keys = i32::from(key) - grab_key;
			let moved: Vec<Note> = origin
				.iter()
				.enumerate()
				.map(|(position, note)| {
					if !state.selected.contains(&position) {
						return *note;
					}

					let latest = i64::from(layout.steps.saturating_sub(note.length.max(1)));
					let start = (i64::from(note.start) + shift_steps).clamp(0, latest) as u32;
					let moved_key = (i32::from(note.key) + shift_keys)
						.clamp(i32::from(layout.lowest), i32::from(layout.highest));

					Note {
						start,
						key: moved_key as u8,
						..*note
					}
				})
				.collect();

			if moved != notes {
				if shift_keys != 0 && state.preview != Some(key) {
					preview(studio, slot, key, state);
				}

				studio.project.set_notes(index, &moved, studio.commands);
			}
		}
		Drag::Resize { grab_step, origin } => {
			let change = step.round() as i64 - grab_step;
			let resized: Vec<Note> = origin
				.iter()
				.enumerate()
				.map(|(position, note)| {
					if !state.selected.contains(&position) {
						return *note;
					}

					let room = i64::from(layout.steps.saturating_sub(note.start).max(1));
					let length = (i64::from(note.length) + change).clamp(1, room) as u32;

					Note { length, ..*note }
				})
				.collect();

			if let Some(first) = state.selected.first().and_then(|first| resized.get(*first)) {
				state.note_length = first.length;
			}

			if resized != notes {
				studio.project.set_notes(index, &resized, studio.commands);
			}
		}
		Drag::Marquee { origin, base } => {
			let area = Rect::from_two_pos(origin, pointer);

			state.marquee = Some(area);
			state.selected = base;
			state.selected.extend(
				notes
					.iter()
					.enumerate()
					.filter(|(_, note)| layout.note_rect(note).intersects(area))
					.map(|(position, _)| position),
			);
		}
		Drag::Erase => {
			let touched: BTreeSet<usize> = notes
				.iter()
				.enumerate()
				.filter(|(_, note)| layout.note_rect(note).contains(pointer))
				.map(|(position, _)| position)
				.collect();

			if !touched.is_empty() {
				remove_notes(studio, state, index, notes, &touched);
			}
		}
		Drag::Velocity => {
			let velocity =
				((layout.velocity.bottom() - pointer.y) / layout.velocity.height()).clamp(0.0, 1.0);
			let column = step.floor() as u32;
			let restrict = !state.selected.is_empty();
			let changed: Vec<Note> = notes
				.iter()
				.enumerate()
				.map(|(position, note)| {
					let in_column = note.start == column;
					let allowed = !restrict || state.selected.contains(&position);

					if in_column && allowed {
						Note { velocity, ..*note }
					} else {
						*note
					}
				})
				.collect();

			if changed != notes {
				studio.project.set_notes(index, &changed, studio.commands);
			}
		}
	}
}

fn handle_keys(
	ui: &Ui,
	studio: &mut Studio<'_>,
	state: &mut PianoRollState,
	index: usize,
	notes: &[Note],
	layout: &Layout,
) {
	if ui.ctx().egui_wants_keyboard_input() {
		return;
	}

	let (delete, select_all, duplicate, clear) = ui.input_mut(|input| {
		(
			input.consume_key(Modifiers::NONE, Key::Delete),
			input.consume_key(Modifiers::COMMAND, Key::A),
			input.consume_key(Modifiers::COMMAND, Key::D),
			input.consume_key(Modifiers::NONE, Key::Escape),
		)
	});

	if delete && !state.selected.is_empty() {
		let selected = state.selected.clone();
		remove_notes(studio, state, index, notes, &selected);
	}

	if select_all {
		state.selected = (0..notes.len()).collect();
	}

	if clear {
		state.selected.clear();
	}

	if duplicate && !state.selected.is_empty() {
		let chosen: Vec<Note> = state
			.selected
			.iter()
			.filter_map(|position| notes.get(*position))
			.copied()
			.collect();
		let first = chosen.iter().map(|note| note.start).min().unwrap_or(0);
		let last = chosen.iter().map(Note::end).max().unwrap_or(0);
		let span = last - first;
		let mut updated = notes.to_vec();
		let mut copies = BTreeSet::new();

		for note in chosen {
			if note.end() + span <= layout.steps {
				copies.insert(updated.len());
				updated.push(Note {
					start: note.start + span,
					..note
				});
			}
		}

		if !copies.is_empty() {
			studio.project.set_notes(index, &updated, studio.commands);
			state.selected = copies;
		}
	}
}

fn add_note(
	studio: &mut Studio<'_>,
	state: &mut PianoRollState,
	index: usize,
	notes: &[Note],
	step: f32,
	key: u8,
	layout: &Layout,
) {
	let start = step.floor() as u32;

	if start >= layout.steps {
		return;
	}

	let note = Note {
		start,
		length: state.note_length.min(layout.steps - start).max(1),
		key,
		velocity: studio.project.default_velocity(),
	};
	let mut updated: Vec<Note> = notes
		.iter()
		.filter(|existing| !(existing.key == key && existing.start == start))
		.copied()
		.collect();

	updated.push(note);
	studio.project.set_notes(index, &updated, studio.commands);
	state.selected = BTreeSet::from([updated.len() - 1]);

	if let Some(slot) = studio.project.channel(index).map(|channel| channel.slot) {
		preview(studio, slot, key, state);
	}
}

fn remove_notes(
	studio: &mut Studio<'_>,
	state: &mut PianoRollState,
	index: usize,
	notes: &[Note],
	removed: &BTreeSet<usize>,
) {
	let kept: Vec<Note> = notes
		.iter()
		.enumerate()
		.filter(|(position, _)| !removed.contains(position))
		.map(|(_, note)| *note)
		.collect();

	studio.project.set_notes(index, &kept, studio.commands);
	state.selected.clear();
}

fn preview(studio: &mut Studio<'_>, slot: usize, key: u8, state: &mut PianoRollState) {
	stop_preview(studio, slot, state);
	studio.commands.push(EngineCommand::NoteOn {
		slot,
		note: key,
		velocity: studio.project.default_velocity(),
	});
	state.preview = Some(key);
}

fn stop_preview(studio: &mut Studio<'_>, slot: usize, state: &mut PianoRollState) {
	if let Some(note) = state.preview.take() {
		studio.commands.push(EngineCommand::NoteOff { slot, note });
	}
}
