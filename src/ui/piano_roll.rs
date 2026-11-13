use eframe::egui::{
	Align2, Color32, CornerRadius, CursorIcon, FontId, PointerButton, Rect, RichText, ScrollArea, Sense,
	Stroke, StrokeKind, Ui, pos2, vec2,
};

use super::Studio;
use crate::dsp::units::{NoteName, SEMITONES_PER_OCTAVE};
use crate::engine::{EngineCommand, Note};
use crate::project::PlayMode;

const KEY_COLUMN_WIDTH: f32 = 48.0;
const NOTE_LENGTHS: [u32; 6] = [1, 2, 3, 4, 8, 16];
const LABEL_FONT: f32 = 10.0;
const RESIZE_HANDLE: f32 = 6.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum NoteDrag {
	Move { note: usize, grab_steps: u32 },
	Resize { note: usize },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PianoRollState {
	pub note_length: u32,
	drag: Option<NoteDrag>,
	preview: Option<u8>,
}

impl Default for PianoRollState {
	fn default() -> Self {
		Self {
			note_length: 1,
			drag: None,
			preview: None,
		}
	}
}

pub fn show(ui: &mut Ui, studio: &mut Studio<'_>, state: &mut PianoRollState) {
	let Some(index) = studio.project.selected() else {
		ui.label(RichText::new("Select a channel in the channel rack").weak());

		return;
	};

	header(ui, studio, state, index);
	ui.separator();

	ScrollArea::both()
		.auto_shrink([false, false])
		.show(ui, |ui| grid(ui, studio, state, index));
}

fn header(ui: &mut Ui, studio: &mut Studio<'_>, state: &mut PianoRollState, index: usize) {
	let Some(channel) = studio.project.channel(index) else {
		return;
	};

	let name = channel.name.clone();
	let melodic = channel.kind.is_melodic();

	ui.horizontal(|ui| {
		ui.heading(format!("Piano roll · {name}"));
		ui.label("Note length");

		for length in NOTE_LENGTHS {
			ui.selectable_value(&mut state.note_length, length, format!("{length}"));
		}

		if ui.button("Clear").clicked() {
			studio.project.clear_notes(index, studio.commands);
		}

		if !melodic {
			ui.label(RichText::new("Drums ignore pitch").weak());
		}
	});
}

fn grid(ui: &mut Ui, studio: &mut Studio<'_>, state: &mut PianoRollState, index: usize) {
	let lowest = studio.settings.ui.piano_roll_lowest_note;
	let highest = studio.settings.ui.piano_roll_highest_note;
	let row_height = studio.settings.ui.piano_roll_row_height;
	let step_width = studio.settings.ui.step_width;
	let steps = studio.project.pattern_steps();
	let steps_per_beat = studio.project.steps_per_beat();
	let beats_per_bar = studio.settings.engine.beats_per_bar.max(1);
	let rows = u32::from(highest - lowest) + 1;
	let size = vec2(
		KEY_COLUMN_WIDTH + step_width * steps as f32,
		row_height * rows as f32,
	);
	let (rect, response) = ui.allocate_exact_size(size, Sense::click_and_drag());
	let painter = ui.painter_at(rect);
	let theme = *studio.theme;
	let grid_left = rect.left() + KEY_COLUMN_WIDTH;
	let row_top = |key: u8| rect.top() + f32::from(highest - key) * row_height;

	for key in lowest..=highest {
		let top = row_top(key);
		let black = NoteName(key).is_black_key();
		let key_rect = Rect::from_min_size(pos2(rect.left(), top), vec2(KEY_COLUMN_WIDTH, row_height));
		let row_rect = Rect::from_min_max(pos2(grid_left, top), pos2(rect.right(), top + row_height));

		painter.rect_filled(
			key_rect,
			CornerRadius::ZERO,
			if black { theme.black_key } else { theme.white_key },
		);
		painter.rect_filled(
			row_rect,
			CornerRadius::ZERO,
			if black {
				ui.visuals().extreme_bg_color
			} else {
				ui.visuals().faint_bg_color
			},
		);

		if key % SEMITONES_PER_OCTAVE == 0 {
			painter.text(
				key_rect.right_center() - vec2(4.0, 0.0),
				Align2::RIGHT_CENTER,
				NoteName(key).to_string(),
				FontId::proportional(LABEL_FONT),
				theme.black_key,
			);
			painter.line_segment(
				[row_rect.left_bottom(), row_rect.right_bottom()],
				Stroke::new(1.0, ui.visuals().widgets.noninteractive.bg_stroke.color),
			);
		}
	}

	for step in 0..=steps {
		let x = grid_left + step as f32 * step_width;
		let strength = if step % (steps_per_beat * beats_per_bar) == 0 {
			0.6
		} else if step % steps_per_beat == 0 {
			0.35
		} else {
			0.12
		};

		painter.line_segment(
			[pos2(x, rect.top()), pos2(x, rect.bottom())],
			Stroke::new(1.0, Color32::from_white_alpha((strength * 255.0) as u8)),
		);
	}

	let Some(slot) = studio.project.channel(index).map(|channel| channel.slot) else {
		return;
	};

	for note in studio.project.pattern().notes(slot) {
		if note.key < lowest || note.key > highest {
			continue;
		}

		let left = grid_left + note.start as f32 * step_width;
		let width = (note.length.max(1) as f32 * step_width).min(rect.right() - left);
		let note_rect = Rect::from_min_size(
			pos2(left + 1.0, row_top(note.key) + 1.0),
			vec2(width - 2.0, row_height - 2.0),
		);

		painter.rect_filled(note_rect, CornerRadius::same(2), theme.note);
		painter.rect_stroke(
			note_rect,
			CornerRadius::same(2),
			Stroke::new(1.0, theme.note.gamma_multiply(0.5)),
			StrokeKind::Inside,
		);
	}

	if let Some(step) = studio
		.status
		.step
		.filter(|_| studio.project.mode() == PlayMode::Pattern)
	{
		let x = grid_left + (step as f32 + 0.5) * step_width;

		painter.line_segment(
			[pos2(x, rect.top()), pos2(x, rect.bottom())],
			Stroke::new(2.0, theme.playhead),
		);
	}

	let Some(pointer) = response.interact_pointer_pos().or_else(|| response.hover_pos()) else {
		return;
	};

	let step = ((pointer.x - grid_left).max(0.0) / step_width) as u32;
	let row = ((pointer.y - rect.top()).max(0.0) / row_height) as u32;
	let key = highest.saturating_sub(row.min(u32::from(highest - lowest)) as u8);
	let on_keys = pointer.x < grid_left;
	let hovered_note = (!on_keys)
		.then(|| studio.project.pattern().note_at(slot, step, key))
		.flatten();
	let near_edge = hovered_note.is_some_and(|note_index| {
		let note = studio.project.pattern().notes(slot)[note_index];
		let right = grid_left + note.end() as f32 * step_width;

		pointer.x >= right - RESIZE_HANDLE
	});

	if state.drag.is_none() && hovered_note.is_some() {
		ui.ctx().set_cursor_icon(if near_edge {
			CursorIcon::ResizeHorizontal
		} else {
			CursorIcon::Grab
		});
	}

	if response.drag_started_by(PointerButton::Primary) || response.clicked_by(PointerButton::Primary) {
		if on_keys {
			preview(studio, slot, key, state);
		} else if let Some(note_index) = hovered_note {
			let note = studio.project.pattern().notes(slot)[note_index];
			state.drag = Some(if near_edge {
				NoteDrag::Resize { note: note_index }
			} else {
				NoteDrag::Move {
					note: note_index,
					grab_steps: step.saturating_sub(note.start),
				}
			});
			preview(studio, slot, note.key, state);
		} else if step < steps {
			let velocity = studio.project.default_velocity();
			let note = Note {
				start: step,
				length: state.note_length.min(steps - step).max(1),
				key,
				velocity,
			};

			studio.project.add_note(index, note, studio.commands);
			state.drag = studio
				.project
				.pattern()
				.notes(slot)
				.iter()
				.position(|existing| existing.start == step && existing.key == key)
				.map(|note| NoteDrag::Move { note, grab_steps: 0 });
			preview(studio, slot, key, state);
		}
	}

	if response.dragged_by(PointerButton::Primary)
		&& let Some(drag) = state.drag
	{
		drag_note(studio, state, index, slot, drag, step, key, steps);
	}

	if ui.input(|input| input.pointer.secondary_down())
		&& !on_keys
		&& rect.contains(pointer)
		&& let Some(note_index) = hovered_note
	{
		studio.project.remove_note(index, note_index, studio.commands);
	}

	if !ui.input(|input| input.pointer.primary_down()) {
		state.drag = None;
		stop_preview(studio, slot, state);
	}

	response.on_hover_text(
		"Left-click to add a note, drag to move, drag the right edge to resize, right-click to delete. 		Click the keys to listen.",
	);
}

#[allow(clippy::too_many_arguments)]
fn drag_note(
	studio: &mut Studio<'_>,
	state: &mut PianoRollState,
	index: usize,
	slot: usize,
	drag: NoteDrag,
	step: u32,
	key: u8,
	steps: u32,
) {
	let note_index = match drag {
		NoteDrag::Move { note, .. } | NoteDrag::Resize { note } => note,
	};

	let Some(current) = studio.project.pattern().notes(slot).get(note_index).copied() else {
		state.drag = None;

		return;
	};

	let updated = match drag {
		NoteDrag::Move { grab_steps, .. } => {
			let start = step
				.saturating_sub(grab_steps)
				.min(steps.saturating_sub(current.length.max(1)));

			Note {
				start,
				key,
				..current
			}
		}
		NoteDrag::Resize { .. } => {
			let length = (step + 1)
				.saturating_sub(current.start)
				.clamp(1, steps - current.start);
			state.note_length = length;

			Note { length, ..current }
		}
	};

	if updated != current {
		if updated.key != current.key {
			stop_preview(studio, slot, state);
			preview(studio, slot, updated.key, state);
		}

		studio
			.project
			.update_note(index, note_index, updated, studio.commands);
	}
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
