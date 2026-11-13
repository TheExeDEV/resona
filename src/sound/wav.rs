use std::path::Path;

use hound::{SampleFormat, WavReader, WavSpec, WavWriter};
use serde::{Deserialize, Serialize};
use thiserror::Error;

use super::AudioClip;

#[derive(Debug, Error)]
pub enum WavError {
	#[error("cannot read or write the WAV file: {0}")]
	Wav(#[from] hound::Error),

	#[error("the file has no audio channels")]
	NoChannels,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WavFormat {
	Pcm16,
	Pcm24,
	#[default]
	Float32,
}

impl WavFormat {
	pub const ALL: [Self; 3] = [Self::Pcm16, Self::Pcm24, Self::Float32];

	pub const fn label(self) -> &'static str {
		match self {
			Self::Pcm16 => "16-bit PCM",
			Self::Pcm24 => "24-bit PCM",
			Self::Float32 => "32-bit float",
		}
	}
}

pub fn read(path: &Path) -> Result<AudioClip, WavError> {
	let mut reader = WavReader::open(path)?;
	let spec = reader.spec();
	let channels = usize::from(spec.channels);

	if channels == 0 {
		return Err(WavError::NoChannels);
	}

	let samples: Vec<f32> = match spec.sample_format {
		SampleFormat::Float => reader.samples::<f32>().collect::<Result<_, _>>()?,
		SampleFormat::Int => {
			let scale = 1.0 / (1i64 << (spec.bits_per_sample.clamp(1, 32) - 1)) as f32;

			reader
				.samples::<i32>()
				.map(|sample| sample.map(|value| value as f32 * scale))
				.collect::<Result<_, _>>()?
		}
	};

	Ok(AudioClip::from_interleaved(spec.sample_rate, channels, &samples))
}

pub fn write(path: &Path, clip: &AudioClip, format: WavFormat) -> Result<(), WavError> {
	let (bits_per_sample, sample_format) = match format {
		WavFormat::Pcm16 => (16, SampleFormat::Int),
		WavFormat::Pcm24 => (24, SampleFormat::Int),
		WavFormat::Float32 => (32, SampleFormat::Float),
	};

	let spec = WavSpec {
		channels: 2,
		sample_rate: clip.sample_rate(),
		bits_per_sample,
		sample_format,
	};

	let mut writer = WavWriter::create(path, spec)?;

	for (&left, &right) in clip.left().iter().zip(clip.right()) {
		for sample in [left, right] {
			match format {
				WavFormat::Float32 => writer.write_sample(sample)?,
				WavFormat::Pcm16 => writer.write_sample(quantize(sample, 16) as i16)?,
				WavFormat::Pcm24 => writer.write_sample(quantize(sample, 24))?,
			}
		}
	}

	writer.finalize()?;

	Ok(())
}

fn quantize(sample: f32, bits: u32) -> i32 {
	let max = ((1i64 << (bits - 1)) - 1) as f32;

	(sample.clamp(-1.0, 1.0) * max).round() as i32
}
