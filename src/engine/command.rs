use crate::dsp::{EnvelopeParams, Waveform};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum EngineCommand {
	Play,
	Pause,
	Stop,
	Seek(u64),
	SetTempo(f32),
	SetMasterGain(f32),
	SetMetronome(bool),
	NoteOn { note: u8, velocity: f32 },
	NoteOff { note: u8 },
	AllNotesOff,
	SetWaveform(Waveform),
	SetEnvelope(EnvelopeParams),
}
