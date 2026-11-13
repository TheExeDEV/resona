use std::fmt;

pub const MIDI_A4: u8 = 69;

pub const MIDI_MAX: u8 = 127;

pub const SEMITONES_PER_OCTAVE: u8 = 12;

pub const SILENCE_DB: f32 = -120.0;

const NOTE_NAMES: [&str; SEMITONES_PER_OCTAVE as usize] =
	["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];

#[inline]
pub fn midi_to_frequency(note: u8, tuning_hz: f32) -> f32 {
	let semitones = f32::from(note) - f32::from(MIDI_A4);

	tuning_hz * (semitones / f32::from(SEMITONES_PER_OCTAVE)).exp2()
}

#[inline]
pub fn db_to_gain(db: f32) -> f32 {
	if db <= SILENCE_DB {
		0.0
	} else {
		10f32.powf(db / 20.0)
	}
}

#[inline]
pub fn gain_to_db(gain: f32) -> f32 {
	if gain <= 0.0 {
		SILENCE_DB
	} else {
		(20.0 * gain.log10()).max(SILENCE_DB)
	}
}

#[inline]
pub fn octave_start_note(octave: u8) -> u8 {
	(octave.saturating_add(1))
		.saturating_mul(SEMITONES_PER_OCTAVE)
		.min(MIDI_MAX)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NoteName(pub u8);

impl NoteName {
	pub fn is_black_key(self) -> bool {
		matches!(self.0 % SEMITONES_PER_OCTAVE, 1 | 3 | 6 | 8 | 10)
	}
}

impl fmt::Display for NoteName {
	fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
		let name = NOTE_NAMES[usize::from(self.0 % SEMITONES_PER_OCTAVE)];
		let octave = i16::from(self.0 / SEMITONES_PER_OCTAVE) - 1;

		write!(formatter, "{name}{octave}")
	}
}
