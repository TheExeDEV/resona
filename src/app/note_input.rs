use eframe::egui::Key;

use crate::dsp::units::{MIDI_MAX, octave_start_note};
use crate::engine::EngineCommand;

const MAX_OCTAVE: u8 = 8;

#[derive(Clone, Debug)]
pub struct NoteInput {
	octave: u8,
	velocity: f32,
	held: Vec<(Key, u8, usize)>,
}

impl NoteInput {
	pub fn new(octave: u8, velocity: f32) -> Self {
		Self {
			octave: octave.min(MAX_OCTAVE),
			velocity,
			held: Vec::new(),
		}
	}

	pub fn octave(&self) -> u8 {
		self.octave
	}

	pub fn any_held(&self) -> bool {
		!self.held.is_empty()
	}

	pub fn shift_octave(&mut self, up: bool) {
		self.octave = if up {
			(self.octave + 1).min(MAX_OCTAVE)
		} else {
			self.octave.saturating_sub(1)
		};
	}

	pub fn press(&mut self, key: Key, offset: u8, slot: usize, commands: &mut Vec<EngineCommand>) {
		if self.held.iter().any(|&(held, _, _)| held == key) {
			return;
		}

		let Some(note) = octave_start_note(self.octave)
			.checked_add(offset)
			.filter(|&note| note <= MIDI_MAX)
		else {
			return;
		};

		commands.push(EngineCommand::NoteOn {
			slot,
			note,
			velocity: self.velocity,
		});
		self.held.push((key, note, slot));
	}

	pub fn release(&mut self, key: Key, commands: &mut Vec<EngineCommand>) {
		if let Some(index) = self.held.iter().position(|&(held, _, _)| held == key) {
			let (_, note, slot) = self.held.swap_remove(index);

			commands.push(EngineCommand::NoteOff { slot, note });
		}
	}

	pub fn release_all(&mut self, commands: &mut Vec<EngineCommand>) {
		for (_, note, slot) in self.held.drain(..) {
			commands.push(EngineCommand::NoteOff { slot, note });
		}
	}
}
