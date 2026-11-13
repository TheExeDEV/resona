use std::sync::Arc;

use crate::dsp::units::SEMITONES_PER_OCTAVE;
use crate::sound::AudioClip;

#[derive(Clone, Copy, Debug, Default)]
struct SamplerVoice {
	active: bool,
	note: u8,
	position: f64,
	rate: f64,
	velocity: f32,
	released: bool,
	level: f32,
	started_at: u64,
}

#[derive(Debug)]
pub struct Sampler {
	output_rate: f32,
	clip: Option<Arc<AudioClip>>,
	root_note: u8,
	voices: Box<[SamplerVoice]>,
	release_step: f32,
	note_counter: u64,
}

impl Sampler {
	pub fn new(output_rate: f32, voices: usize, release_ms: f32) -> Self {
		let release_samples = (release_ms.max(0.1) * 0.001 * output_rate).max(1.0);

		Self {
			output_rate,
			clip: None,
			root_note: 60,
			voices: vec![SamplerVoice::default(); voices.max(1)].into_boxed_slice(),
			release_step: 1.0 / release_samples,
			note_counter: 0,
		}
	}

	pub fn set_clip(&mut self, clip: Option<Arc<AudioClip>>) -> Option<Arc<AudioClip>> {
		self.voices.iter_mut().for_each(|voice| voice.active = false);

		std::mem::replace(&mut self.clip, clip)
	}

	pub fn has_clip(&self) -> bool {
		self.clip.as_ref().is_some_and(|clip| !clip.is_empty())
	}

	pub fn set_root_note(&mut self, note: u8) {
		self.root_note = note;
	}

	pub fn active_voices(&self) -> usize {
		self.voices.iter().filter(|voice| voice.active).count()
	}

	pub fn note_on(&mut self, note: u8, velocity: f32) {
		let Some(clip) = &self.clip else {
			return;
		};

		let semitones = f64::from(note) - f64::from(self.root_note);
		let rate = (semitones / f64::from(SEMITONES_PER_OCTAVE)).exp2() * f64::from(clip.sample_rate())
			/ f64::from(self.output_rate);

		self.note_counter += 1;

		let index = self
			.voices
			.iter()
			.position(|voice| !voice.active)
			.unwrap_or_else(|| self.oldest_voice());

		self.voices[index] = SamplerVoice {
			active: true,
			note,
			position: 0.0,
			rate,
			velocity: velocity.clamp(0.0, 1.0),
			released: false,
			level: 1.0,
			started_at: self.note_counter,
		};
	}

	pub fn note_off(&mut self, note: u8) {
		for voice in self
			.voices
			.iter_mut()
			.filter(|voice| voice.active && voice.note == note)
		{
			voice.released = true;
		}
	}

	pub fn all_notes_off(&mut self) {
		self.voices.iter_mut().for_each(|voice| voice.released = true);
	}

	pub fn render(&mut self, left: &mut [f32], right: &mut [f32]) {
		let Some(clip) = &self.clip else {
			return;
		};

		let length = clip.len();

		for voice in self.voices.iter_mut().filter(|voice| voice.active) {
			for (left_sample, right_sample) in left.iter_mut().zip(right.iter_mut()) {
				let index = voice.position as usize;

				if index + 1 >= length || voice.level <= 0.0 {
					voice.active = false;

					break;
				}

				let fraction = (voice.position - index as f64) as f32;
				let (left_now, right_now) = clip.frame(index);
				let (left_next, right_next) = clip.frame(index + 1);
				let amplitude = voice.velocity * voice.level;

				*left_sample += (left_now + (left_next - left_now) * fraction) * amplitude;
				*right_sample += (right_now + (right_next - right_now) * fraction) * amplitude;

				voice.position += voice.rate;

				if voice.released {
					voice.level -= self.release_step;
				}
			}
		}
	}

	fn oldest_voice(&self) -> usize {
		self.voices
			.iter()
			.enumerate()
			.min_by_key(|(_, voice)| voice.started_at)
			.map_or(0, |(index, _)| index)
	}
}
