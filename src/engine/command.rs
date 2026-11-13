use std::sync::Arc;

use super::Note;
use crate::dsp::{EnvelopeParams, Waveform};
use crate::effects::{EffectUnit, ParamValues};
use crate::instruments::{DrumParams, InstrumentKind};
use crate::sound::AudioClip;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MixerTarget {
	Channel(usize),
	Master,
}

#[derive(Clone, Debug)]
pub struct PreviewRequest {
	pub clip: Arc<AudioClip>,
	pub start: usize,
	pub end: usize,
}

#[derive(Debug)]
pub enum EngineCommand {
	Play,
	Pause,
	Stop,
	Seek(u64),
	SetTempo(f32),
	SetMasterGain(f32),
	SetMetronome(bool),
	SetPatternLength(u32),
	SetChannel {
		slot: usize,
		kind: Option<InstrumentKind>,
	},
	SetChannelGain {
		slot: usize,
		gain: f32,
	},
	SetChannelPan {
		slot: usize,
		pan: f32,
	},
	SetChannelMute {
		slot: usize,
		muted: bool,
	},
	SetChannelSolo {
		slot: usize,
		solo: bool,
	},
	SetWaveform {
		slot: usize,
		waveform: Waveform,
	},
	SetEnvelope {
		slot: usize,
		envelope: EnvelopeParams,
	},
	SetDrum {
		slot: usize,
		params: DrumParams,
	},
	SetSample {
		slot: usize,
		clip: Option<Arc<AudioClip>>,
	},
	SetRootNote {
		slot: usize,
		note: u8,
	},
	SetNotes {
		slot: usize,
		notes: Box<[Note]>,
	},
	NoteOn {
		slot: usize,
		note: u8,
		velocity: f32,
	},
	NoteOff {
		slot: usize,
		note: u8,
	},
	AllNotesOff,
	SetInsert {
		target: MixerTarget,
		index: usize,
		unit: Option<Box<EffectUnit>>,
	},
	SetInsertValues {
		target: MixerTarget,
		index: usize,
		values: ParamValues,
	},
	SetInsertBypass {
		target: MixerTarget,
		index: usize,
		bypass: bool,
	},
	Preview(Option<PreviewRequest>),
}

#[derive(Debug)]
pub enum Garbage {
	Effect(Box<EffectUnit>),
	Clip(Arc<AudioClip>),
	Notes(Box<[Note]>),
}
