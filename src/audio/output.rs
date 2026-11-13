use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{
	BufferSize, Device, FromSample, Host, SampleFormat, SizedSample, Stream, StreamConfig,
	SupportedBufferSize, SupportedStreamConfig,
};
use thiserror::Error;

use crate::config::AudioSettings;
use crate::engine::{Engine, StreamFormat};

#[derive(Debug, Error)]
pub enum AudioError {
	#[error("no audio output device is available")]
	NoOutputDevice,

	#[error("no microphone or other input device is available")]
	NoInputDevice,

	#[error("the audio device does not support {0} samples")]
	UnsupportedSampleFormat(SampleFormat),

	#[error("audio device error: {0}")]
	Device(#[from] cpal::Error),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OutputInfo {
	pub device_name: String,
	pub sample_rate: u32,
	pub channels: u16,
	pub sample_format: String,
	pub buffer_frames: Option<u32>,
}

impl OutputInfo {
	pub fn latency_ms(&self) -> Option<f32> {
		self.buffer_frames
			.map(|frames| frames as f32 * 1000.0 / self.sample_rate as f32)
	}
}

pub struct AudioOutput {
	stream: Stream,
	info: OutputInfo,
}

impl std::fmt::Debug for AudioOutput {
	fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		formatter
			.debug_struct("AudioOutput")
			.field("info", &self.info)
			.finish_non_exhaustive()
	}
}

impl AudioOutput {
	pub fn open<Extra>(
		settings: &AudioSettings,
		build_engine: impl FnOnce(StreamFormat) -> (Engine, Extra),
	) -> Result<(Self, Extra), AudioError> {
		let host = cpal::default_host();
		let device = select_device(&host, settings.output_device.as_deref())?;
		let supported = select_config(&device, settings.sample_rate)?;
		let sample_format = supported.sample_format();

		let mut config = supported.config();
		config.buffer_size = select_buffer_size(supported.buffer_size(), settings.buffer_frames);

		let (engine, extra) = build_engine(StreamFormat {
			sample_rate: config.sample_rate,
			channels: usize::from(config.channels),
		});

		let stream = match sample_format {
			SampleFormat::F32 => build_direct_stream(&device, &config, engine)?,
			SampleFormat::F64 => build_converting_stream::<f64>(&device, &config, engine)?,
			SampleFormat::I16 => build_converting_stream::<i16>(&device, &config, engine)?,
			SampleFormat::U16 => build_converting_stream::<u16>(&device, &config, engine)?,
			SampleFormat::I32 => build_converting_stream::<i32>(&device, &config, engine)?,
			SampleFormat::U32 => build_converting_stream::<u32>(&device, &config, engine)?,
			SampleFormat::I8 => build_converting_stream::<i8>(&device, &config, engine)?,
			SampleFormat::U8 => build_converting_stream::<u8>(&device, &config, engine)?,
			other => return Err(AudioError::UnsupportedSampleFormat(other)),
		};

		stream.play()?;

		let info = OutputInfo {
			device_name: device_name(&device),
			sample_rate: config.sample_rate,
			channels: config.channels,
			sample_format: sample_format.to_string(),
			buffer_frames: stream.buffer_size().ok().or(match config.buffer_size {
				BufferSize::Fixed(frames) => Some(frames),
				BufferSize::Default => None,
			}),
		};

		log::info!(
			"audio output: {} — {} Hz, {} ch, {}",
			info.device_name,
			info.sample_rate,
			info.channels,
			info.sample_format
		);

		Ok((Self { stream, info }, extra))
	}

	pub fn info(&self) -> &OutputInfo {
		&self.info
	}

	pub fn pause(&self) -> Result<(), AudioError> {
		Ok(self.stream.pause()?)
	}

	pub fn resume(&self) -> Result<(), AudioError> {
		Ok(self.stream.play()?)
	}
}

fn select_device(host: &Host, preferred_name: Option<&str>) -> Result<Device, AudioError> {
	if let Some(name) = preferred_name {
		let found = host.output_devices()?.find(|device| {
			device
				.description()
				.is_ok_and(|description| description.name() == name)
		});

		match found {
			Some(device) => return Ok(device),
			None => log::warn!("output device '{name}' not found, using the default device"),
		}
	}

	host.default_output_device().ok_or(AudioError::NoOutputDevice)
}

fn select_config(device: &Device, preferred_rate: Option<u32>) -> Result<SupportedStreamConfig, AudioError> {
	let default = device.default_output_config()?;

	let Some(rate) = preferred_rate.filter(|&rate| rate != default.sample_rate()) else {
		return Ok(default);
	};

	let matching = device.supported_output_configs()?.find_map(|range| {
		let compatible =
			range.channels() == default.channels() && range.sample_format() == default.sample_format();

		compatible.then(|| range.try_with_sample_rate(rate)).flatten()
	});

	Ok(matching.unwrap_or_else(|| {
		log::warn!(
			"sample rate {rate} Hz is not supported, using {} Hz",
			default.sample_rate()
		);

		default
	}))
}

fn select_buffer_size(supported: &SupportedBufferSize, preferred_frames: Option<u32>) -> BufferSize {
	match (supported, preferred_frames) {
		(SupportedBufferSize::Range { min, max }, Some(frames)) => {
			BufferSize::Fixed(frames.clamp(*min, *max))
		}
		_ => BufferSize::Default,
	}
}

fn device_name(device: &Device) -> String {
	device
		.description()
		.map(|description| description.name().to_owned())
		.unwrap_or_else(|_| device.to_string())
}

fn report_stream_error(error: cpal::Error) {
	log::error!("audio stream error: {error}");
}

fn build_direct_stream(
	device: &Device,
	config: &StreamConfig,
	mut engine: Engine,
) -> Result<Stream, AudioError> {
	let stream = device.build_output_stream::<f32, _, _>(
		*config,
		move |output, _| engine.render(output),
		report_stream_error,
		None,
	)?;

	Ok(stream)
}

fn build_converting_stream<T>(
	device: &Device,
	config: &StreamConfig,
	mut engine: Engine,
) -> Result<Stream, AudioError>
where
	T: SizedSample + FromSample<f32> + Send + 'static,
{
	let mut scratch = vec![0.0f32; engine.block_samples()].into_boxed_slice();

	let stream = device.build_output_stream::<T, _, _>(
		*config,
		move |output: &mut [T], _| {
			for chunk in output.chunks_mut(scratch.len()) {
				let block = &mut scratch[..chunk.len()];

				engine.render(block);

				for (target, &sample) in chunk.iter_mut().zip(block.iter()) {
					*target = T::from_sample(sample);
				}
			}
		},
		report_stream_error,
		None,
	)?;

	Ok(stream)
}
