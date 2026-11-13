use std::sync::Arc;

use super::EffectState;
use crate::dsp::{EnvelopeParams, Waveform};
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
	pub inserts: Vec<EffectState>,
}
