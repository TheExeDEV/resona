use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::engine::Note;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pattern {
	pub name: String,
	pub steps: u32,
	pub color: usize,
	#[serde(default)]
	pub notes: BTreeMap<usize, Vec<Note>>,
}

impl Pattern {
	pub fn new(name: impl Into<String>, steps: u32, color: usize) -> Self {
		Self {
			name: name.into(),
			steps: steps.max(1),
			color,
			notes: BTreeMap::new(),
		}
	}

	pub fn notes(&self, slot: usize) -> &[Note] {
		self.notes.get(&slot).map_or(&[], Vec::as_slice)
	}

	pub fn notes_mut(&mut self, slot: usize) -> &mut Vec<Note> {
		self.notes.entry(slot).or_default()
	}

	pub fn has_step(&self, slot: usize, step: u32) -> bool {
		self.notes(slot).iter().any(|note| note.start == step)
	}

	pub fn note_at(&self, slot: usize, step: u32, key: u8) -> Option<usize> {
		self.notes(slot)
			.iter()
			.position(|note| note.key == key && note.covers(step))
	}

	pub fn is_empty(&self) -> bool {
		self.notes.values().all(Vec::is_empty)
	}

	pub fn remove_slot(&mut self, slot: usize) {
		self.notes.remove(&slot);
	}
}
