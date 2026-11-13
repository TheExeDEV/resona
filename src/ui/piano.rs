use eframe::egui::{
	self, Align2, Color32, CornerRadius, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, vec2,
};

use super::Theme;
use crate::config::UiSettings;
use crate::dsp::units::{MIDI_MAX, NoteName, SEMITONES_PER_OCTAVE, octave_start_note};
use crate::engine::EngineCommand;

const NOTE_COUNT: usize = MIDI_MAX as usize + 1;
const WHITE_KEYS_PER_OCTAVE: usize = 7;
const WHITE_SEMITONES: [u8; WHITE_KEYS_PER_OCTAVE] = [0, 2, 4, 5, 7, 9, 11];
const BLACK_KEYS: [(usize, u8); 5] = [(0, 1), (1, 3), (3, 6), (4, 8), (5, 10)];
const BLACK_KEY_WIDTH: f32 = 0.6;
const BLACK_KEY_HEIGHT: f32 = 0.62;
const KEY_RADIUS: u8 = 3;
const LABEL_FONT_SIZE: f32 = 10.0;
const MAX_OCTAVE: u8 = 8;

#[derive(Clone, Debug)]
pub struct Piano {
	base_octave: u8,
	octaves: u8,
	height: f32,
	velocity: f32,
	holds: [u8; NOTE_COUNT],
	mouse_note: Option<u8>,
}

impl Piano {
	pub fn new(settings: &UiSettings, velocity: f32) -> Self {
		Self {
			base_octave: settings.piano_base_octave.min(MAX_OCTAVE),
			octaves: settings.piano_octaves.max(1),
			height: settings.piano_height,
			velocity,
			holds: [0; NOTE_COUNT],
			mouse_note: None,
		}
	}

	pub fn base_octave(&self) -> u8 {
		self.base_octave
	}

	pub fn shift_octave(&mut self, up: bool) {
		self.base_octave = if up {
			(self.base_octave + 1).min(MAX_OCTAVE)
		} else {
			self.base_octave.saturating_sub(1)
		};
	}

	pub fn note_at_offset(&self, offset: u8) -> Option<u8> {
		let note = octave_start_note(self.base_octave).checked_add(offset)?;

		(note <= MIDI_MAX).then_some(note)
	}

	pub fn is_held(&self, note: u8) -> bool {
		self.holds[usize::from(note)] > 0
	}

	pub fn any_held(&self) -> bool {
		self.holds.iter().any(|&count| count > 0)
	}

	pub fn press(&mut self, note: u8, commands: &mut Vec<EngineCommand>) {
		let count = &mut self.holds[usize::from(note)];

		if *count == 0 {
			commands.push(EngineCommand::NoteOn {
				note,
				velocity: self.velocity,
			});
		}

		*count = count.saturating_add(1);
	}

	pub fn release(&mut self, note: u8, commands: &mut Vec<EngineCommand>) {
		let count = &mut self.holds[usize::from(note)];

		if *count == 0 {
			return;
		}

		*count -= 1;

		if *count == 0 {
			commands.push(EngineCommand::NoteOff { note });
		}
	}

	pub fn release_all(&mut self, commands: &mut Vec<EngineCommand>) {
		if self.any_held() {
			self.holds = [0; NOTE_COUNT];
			self.mouse_note = None;
			commands.push(EngineCommand::AllNotesOff);
		}
	}

	pub fn show(&mut self, ui: &mut Ui, theme: &Theme, commands: &mut Vec<EngineCommand>) {
		let size = vec2(ui.available_width(), self.height);
		let (rect, response) = ui.allocate_exact_size(size, Sense::click_and_drag());
		let layout = KeyboardLayout::new(rect, octave_start_note(self.base_octave), self.octaves);

		let pointer_note = if response.is_pointer_button_down_on() {
			response
				.interact_pointer_pos()
				.and_then(|position| layout.note_at(position))
		} else {
			None
		};

		if pointer_note != self.mouse_note {
			if let Some(note) = self.mouse_note.take() {
				self.release(note, commands);
			}

			if let Some(note) = pointer_note {
				self.press(note, commands);
				self.mouse_note = Some(note);
			}
		}

		self.paint(ui, &layout, theme);
	}

	fn paint(&self, ui: &Ui, layout: &KeyboardLayout, theme: &Theme) {
		let painter = ui.painter_at(layout.rect);
		let outline = Stroke::new(1.0, theme.black_key);
		let radius = CornerRadius {
			sw: KEY_RADIUS,
			se: KEY_RADIUS,
			..CornerRadius::ZERO
		};

		for (note, key) in layout.white_keys() {
			let fill = self.key_fill(note, theme.white_key, theme);

			painter.rect_filled(key, radius, fill);
			painter.rect_stroke(key, radius, outline, StrokeKind::Inside);

			if note % SEMITONES_PER_OCTAVE == 0 {
				painter.text(
					key.center_bottom() - vec2(0.0, 4.0),
					Align2::CENTER_BOTTOM,
					NoteName(note).to_string(),
					FontId::proportional(LABEL_FONT_SIZE),
					theme.black_key,
				);
			}
		}

		for (note, key) in layout.black_keys() {
			painter.rect_filled(key, radius, self.key_fill(note, theme.black_key, theme));
		}
	}

	fn key_fill(&self, note: u8, idle: Color32, theme: &Theme) -> Color32 {
		if self.is_held(note) { theme.accent } else { idle }
	}
}

struct KeyboardLayout {
	rect: Rect,
	first_note: u8,
	white_count: usize,
	white_width: f32,
}

impl KeyboardLayout {
	fn new(rect: Rect, first_note: u8, octaves: u8) -> Self {
		let available_octaves =
			usize::from((MIDI_MAX - first_note.min(MIDI_MAX)) / SEMITONES_PER_OCTAVE).max(1);
		let white_count = usize::from(octaves).min(available_octaves) * WHITE_KEYS_PER_OCTAVE;

		Self {
			rect,
			first_note,
			white_count,
			white_width: rect.width() / white_count as f32,
		}
	}

	fn white_keys(&self) -> impl Iterator<Item = (u8, Rect)> + '_ {
		(0..self.white_count).map(|index| {
			let left = self.rect.left() + index as f32 * self.white_width;
			let key = Rect::from_min_size(
				egui::pos2(left, self.rect.top()),
				vec2(self.white_width, self.rect.height()),
			);

			(self.note_of_white(index), key)
		})
	}

	fn black_keys(&self) -> impl Iterator<Item = (u8, Rect)> + '_ {
		let octaves = self.white_count / WHITE_KEYS_PER_OCTAVE;
		let width = self.white_width * BLACK_KEY_WIDTH;
		let height = self.rect.height() * BLACK_KEY_HEIGHT;

		(0..octaves).flat_map(move |octave| {
			BLACK_KEYS.iter().map(move |&(white_index, semitone)| {
				let boundary = self.rect.left()
					+ (octave * WHITE_KEYS_PER_OCTAVE + white_index + 1) as f32 * self.white_width;
				let key = Rect::from_min_size(
					egui::pos2(boundary - width / 2.0, self.rect.top()),
					vec2(width, height),
				);
				let note = self.first_note + octave as u8 * SEMITONES_PER_OCTAVE + semitone;

				(note, key)
			})
		})
	}

	fn note_of_white(&self, index: usize) -> u8 {
		let octave = (index / WHITE_KEYS_PER_OCTAVE) as u8;

		self.first_note + octave * SEMITONES_PER_OCTAVE + WHITE_SEMITONES[index % WHITE_KEYS_PER_OCTAVE]
	}

	fn note_at(&self, position: Pos2) -> Option<u8> {
		if !self.rect.contains(position) {
			return None;
		}

		if let Some((note, _)) = self.black_keys().find(|(_, key)| key.contains(position)) {
			return Some(note);
		}

		let index = ((position.x - self.rect.left()) / self.white_width) as usize;

		(index < self.white_count).then(|| self.note_of_white(index))
	}
}
