use resona::config::{MetronomeSettings, SynthSettings};
use resona::dsp::{EnvelopeParams, Waveform};
use resona::instruments::{Metronome, MetronomeConfig, Synth, SynthConfig};

const SAMPLE_RATE: f32 = 48_000.0;

fn synth(max_voices: usize) -> Synth {
	Synth::new(SynthConfig {
		max_voices,
		..SynthConfig::from_settings(&SynthSettings::default(), SAMPLE_RATE)
	})
}

fn render(synth: &mut Synth, frames: usize) -> Vec<f32> {
	let mut buffer = vec![0.0; frames];
	synth.render(&mut buffer);
	buffer
}

#[test]
fn idle_synth_is_silent() {
	let mut synth = synth(4);

	assert!(render(&mut synth, 512).iter().all(|&sample| sample == 0.0));
	assert_eq!(synth.active_voices(), 0);
}

#[test]
fn note_on_sounds_and_note_off_fades() {
	let mut synth = synth(4);

	synth.note_on(60, 1.0);
	assert!(render(&mut synth, 4_800).iter().any(|&sample| sample != 0.0));
	assert_eq!(synth.active_voices(), 1);

	synth.note_off(60);
	let release_frames = (EnvelopeParams::default().release_seconds * SAMPLE_RATE) as usize + 64;
	render(&mut synth, release_frames);

	assert_eq!(synth.active_voices(), 0);
	assert!(render(&mut synth, 256).iter().all(|&sample| sample == 0.0));
}

#[test]
fn polyphony_is_limited_by_voice_pool() {
	let mut synth = synth(2);

	synth.note_on(60, 1.0);
	synth.note_on(64, 1.0);
	synth.note_on(67, 1.0);
	render(&mut synth, 64);

	assert_eq!(synth.max_voices(), 2);
	assert_eq!(synth.active_voices(), 2);
}

#[test]
fn voices_free_up_after_stealing() {
	let mut synth = synth(2);

	synth.note_on(60, 1.0);
	synth.note_on(64, 1.0);
	synth.note_on(67, 1.0);
	synth.note_off(60);
	synth.note_off(64);
	synth.note_off(67);

	let release_frames = (EnvelopeParams::default().release_seconds * SAMPLE_RATE) as usize + 64;
	render(&mut synth, release_frames);

	assert_eq!(synth.active_voices(), 0);
}

#[test]
fn repeated_note_reuses_its_voice() {
	let mut synth = synth(4);

	synth.note_on(60, 1.0);
	synth.note_on(60, 1.0);
	render(&mut synth, 64);

	assert_eq!(synth.active_voices(), 1);
}

#[test]
fn all_notes_off_releases_everything() {
	let mut synth = synth(8);

	for note in [48, 52, 55, 60] {
		synth.note_on(note, 0.8);
	}

	synth.all_notes_off();
	let release_frames = (EnvelopeParams::default().release_seconds * SAMPLE_RATE) as usize + 64;
	render(&mut synth, release_frames);

	assert_eq!(synth.active_voices(), 0);
}

#[test]
fn waveform_and_envelope_can_change() {
	let mut synth = synth(4);
	let envelope = EnvelopeParams {
		attack_seconds: 0.5,
		..EnvelopeParams::default()
	};

	synth.set_waveform(Waveform::Square);
	synth.set_envelope(envelope);

	assert_eq!(synth.waveform(), Waveform::Square);
	assert_eq!(synth.envelope(), envelope);
}

const FRAMES_PER_BEAT: f64 = 1_000.0;
const CLICK_FRAMES: usize = 100;
const BEATS: usize = 8;

fn metronome(enabled: bool) -> Metronome {
	Metronome::new(MetronomeConfig {
		enabled,
		click_duration_seconds: CLICK_FRAMES as f32 / SAMPLE_RATE,
		..MetronomeConfig::from_settings(&MetronomeSettings::default(), SAMPLE_RATE)
	})
}

fn render_metronome(metronome: &mut Metronome, chunk_frames: usize) -> Vec<f32> {
	let total = FRAMES_PER_BEAT as usize * BEATS;
	let mut output = vec![0.0; total];
	let mut start = 0;

	while start < total {
		let end = (start + chunk_frames).min(total);
		metronome.render(&mut output[start..end], start as u64, FRAMES_PER_BEAT, 4);
		start = end;
	}

	output
}

#[test]
fn metronome_clicks_on_every_beat_across_block_boundaries() {
	for chunk_frames in [1, 64, 333, 1_000, 4_096] {
		let output = render_metronome(&mut metronome(true), chunk_frames);

		for beat in 0..BEATS {
			let start = beat * FRAMES_PER_BEAT as usize;
			let click = &output[start..start + CLICK_FRAMES];
			let gap = &output[start + CLICK_FRAMES..start + FRAMES_PER_BEAT as usize];

			assert!(
				click.iter().any(|&sample| sample != 0.0),
				"beat {beat}, chunk {chunk_frames}"
			);
			assert!(
				gap.iter().all(|&sample| sample == 0.0),
				"beat {beat}, chunk {chunk_frames}"
			);
		}
	}
}

#[test]
fn disabled_metronome_is_silent() {
	let output = render_metronome(&mut metronome(false), 256);

	assert!(output.iter().all(|&sample| sample == 0.0));
}

#[test]
fn metronome_can_be_toggled() {
	let mut metronome = metronome(false);

	metronome.set_enabled(true);

	assert!(metronome.is_enabled());
}
