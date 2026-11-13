use eframe::egui::{
	Align2, Color32, CornerRadius, FontId, Rect, RichText, ScrollArea, Sense, Stroke, StrokeKind, Ui, pos2,
	vec2,
};

use super::Studio;
use crate::dsp::units::{NoteName, SEMITONES_PER_OCTAVE};
use crate::engine::Note;

const KEY_COLUMN_WIDTH: f32 = 48.0;
const NOTE_LENGTHS: [u32; 6] = [1, 2, 3, 4, 8, 16];
const LABEL_FONT: f32 = 10.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PianoRollState {
	pub note_length: u32,
}

impl Default for PianoRollState {
	fn default() -> Self {
		Self { note_length: 1 }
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

fn grid(ui: &mut Ui, studio: &mut Studio<'_>, state: &PianoRollState, index: usize) {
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
	let (rect, response) = ui.allocate_exact_size(size, Sense::click());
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

	let Some(channel) = studio.project.channel(index) else {
		return;
	};

	for note in &channel.notes {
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

	if let Some(step) = studio.status.step {
		let x = grid_left + (step as f32 + 0.5) * step_width;

		painter.line_segment(
			[pos2(x, rect.top()), pos2(x, rect.bottom())],
			Stroke::new(2.0, theme.playhead),
		);
	}

	if response.clicked()
		&& let Some(position) = response.interact_pointer_pos()
		&& position.x >= grid_left
	{
		let step = ((position.x - grid_left) / step_width) as u32;
		let row = ((position.y - rect.top()) / row_height) as u32;
		let key = highest.saturating_sub(row.min(u32::from(highest - lowest)) as u8);

		if step < steps {
			let existing = channel
				.notes_at(step, key)
				.map(|(note_index, _)| note_index)
				.next();
			let velocity = studio.project.default_velocity();

			match existing {
				Some(note_index) => studio.project.remove_note(index, note_index, studio.commands),
				None => studio.project.add_note(
					index,
					Note {
						start: step,
						length: state.note_length.min(steps - step),
						key,
						velocity,
					},
					studio.commands,
				),
			}
		}
	}
}
