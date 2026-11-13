use crate::dsp::{Envelope, EnvelopeParams, Oscillator, Waveform};

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Voice {
	note: u8,
	velocity: f32,
	held: bool,
	started_at: u64,
	oscillator: Oscillator,
	envelope: Envelope,
}

impl Voice {
	pub(super) fn new(params: &EnvelopeParams, sample_rate: f32) -> Self {
		Self {
			envelope: Envelope::new(params, sample_rate),
			..Self::default()
		}
	}

	pub(super) fn start(
		&mut self,
		note: u8,
		velocity: f32,
		frequency_hz: f32,
		sample_rate: f32,
		started_at: u64,
	) {
		if !self.envelope.is_active() {
			self.oscillator.reset();
		}

		self.note = note;
		self.velocity = velocity;
		self.held = true;
		self.started_at = started_at;
		self.oscillator.set_frequency(frequency_hz, sample_rate);
		self.envelope.note_on();
	}

	pub(super) fn release(&mut self) {
		self.held = false;
		self.envelope.note_off();
	}

	pub(super) fn configure(&mut self, params: &EnvelopeParams, sample_rate: f32) {
		self.envelope.configure(params, sample_rate);
	}

	pub(super) fn note(&self) -> u8 {
		self.note
	}

	pub(super) fn started_at(&self) -> u64 {
		self.started_at
	}

	pub(super) fn is_held(&self) -> bool {
		self.held && self.is_active()
	}

	pub(super) fn is_active(&self) -> bool {
		self.envelope.is_active()
	}

	#[inline]
	pub(super) fn render_into(&mut self, output: &mut [f32], waveform: Waveform, gain: f32) {
		let amplitude = self.velocity * gain;

		for sample in output.iter_mut() {
			if !self.envelope.is_active() {
				self.held = false;

				return;
			}

			*sample += self.oscillator.tick(waveform) * self.envelope.tick() * amplitude;
		}
	}
}
