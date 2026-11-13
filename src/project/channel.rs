use std::sync::Arc;

use super::EffectState;
use crate::dsp::{EnvelopeParams, Waveform};
use crate::engine::Note;
use crate::instruments::{DrumParams, InstrumentKind};
use crate::sound::AudioClip;

#[derive(Clone, Debug)]
pub struct ChannelState {
	pub slot: usize,
	pub name: String,
	pub kind: InstrumentKind,
	pub gain_db: f32,
	pub pan: f32,
	pub muted: bool,
	pub solo: bool,
	pub waveform: Waveform,
	pub envelope: EnvelopeParams,
	pub drum: DrumParams,
	pub sample: Option<Arc<AudioClip>>,
	pub root_note: u8,
	pub notes: Vec<Note>,
	pub inserts: Vec<EffectState>,
}

impl ChannelState {
	pub fn has_step(&self, step: u32) -> bool {
		self.notes.iter().any(|note| note.start == step)
	}

	pub fn notes_at(&self, step: u32, key: u8) -> impl Iterator<Item = (usize, &Note)> {
		self.notes
			.iter()
			.enumerate()
			.filter(move |(_, note)| note.key == key && note.covers(step))
	}
}
