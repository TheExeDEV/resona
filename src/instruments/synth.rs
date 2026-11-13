use super::voice::Voice;
use crate::config::SynthSettings;
use crate::dsp::units::{db_to_gain, midi_to_frequency};
use crate::dsp::{EnvelopeParams, Waveform};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SynthConfig {
	pub sample_rate: f32,
	pub max_voices: usize,
	pub waveform: Waveform,
	pub envelope: EnvelopeParams,
	pub tuning_hz: f32,
	pub voice_gain: f32,
}

impl SynthConfig {
	pub fn from_settings(settings: &SynthSettings, sample_rate: f32) -> Self {
		Self {
			sample_rate,
			max_voices: settings.max_voices.max(1),
			waveform: settings.waveform,
			envelope: settings.envelope,
			tuning_hz: settings.tuning_hz,
			voice_gain: db_to_gain(settings.voice_gain_db),
		}
	}
}

#[derive(Debug)]
pub struct Synth {
	voices: Box<[Voice]>,
	waveform: Waveform,
	envelope: EnvelopeParams,
	sample_rate: f32,
	tuning_hz: f32,
	voice_gain: f32,
	note_counter: u64,
}

impl Synth {
	pub fn new(config: SynthConfig) -> Self {
		let voice = Voice::new(&config.envelope, config.sample_rate);

		Self {
			voices: vec![voice; config.max_voices.max(1)].into_boxed_slice(),
			waveform: config.waveform,
			envelope: config.envelope,
			sample_rate: config.sample_rate,
			tuning_hz: config.tuning_hz,
			voice_gain: config.voice_gain,
			note_counter: 0,
		}
	}

	pub fn note_on(&mut self, note: u8, velocity: f32) {
		let velocity = velocity.clamp(0.0, 1.0);
		let frequency = midi_to_frequency(note, self.tuning_hz);
		let index = self.voice_for(note);

		self.note_counter += 1;
		self.voices[index].start(note, velocity, frequency, self.sample_rate, self.note_counter);
	}

	pub fn note_off(&mut self, note: u8) {
		self.voices
			.iter_mut()
			.filter(|voice| voice.is_held() && voice.note() == note)
			.for_each(Voice::release);
	}

	pub fn all_notes_off(&mut self) {
		self.voices
			.iter_mut()
			.filter(|voice| voice.is_held())
			.for_each(Voice::release);
	}

	pub fn set_waveform(&mut self, waveform: Waveform) {
		self.waveform = waveform;
	}

	pub fn set_envelope(&mut self, envelope: EnvelopeParams) {
		self.envelope = envelope;

		for voice in self.voices.iter_mut() {
			voice.configure(&envelope, self.sample_rate);
		}
	}

	pub fn waveform(&self) -> Waveform {
		self.waveform
	}

	pub fn envelope(&self) -> EnvelopeParams {
		self.envelope
	}

	pub fn max_voices(&self) -> usize {
		self.voices.len()
	}

	pub fn active_voices(&self) -> usize {
		self.voices.iter().filter(|voice| voice.is_active()).count()
	}

	pub fn render(&mut self, output: &mut [f32]) {
		for voice in self.voices.iter_mut().filter(|voice| voice.is_active()) {
			voice.render_into(output, self.waveform, self.voice_gain);
		}
	}

	fn voice_for(&self, note: u8) -> usize {
		let voices = &self.voices;

		let same_note = voices
			.iter()
			.position(|voice| voice.is_active() && voice.note() == note);
		let idle = || voices.iter().position(|voice| !voice.is_active());
		let oldest_where = |predicate: fn(&Voice) -> bool| {
			voices
				.iter()
				.enumerate()
				.filter(|(_, voice)| predicate(voice))
				.min_by_key(|(_, voice)| voice.started_at())
				.map(|(index, _)| index)
		};

		same_note
			.or_else(idle)
			.or_else(|| oldest_where(|voice| !voice.is_held()))
			.or_else(|| oldest_where(|_| true))
			.unwrap_or(0)
	}
}
