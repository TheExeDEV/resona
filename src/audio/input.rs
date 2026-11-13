use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{Device, FromSample, Host, SampleFormat, SizedSample, Stream, StreamConfig};
use rtrb::{Consumer, Producer, RingBuffer};

use super::AudioError;
use crate::config::RecordingSettings;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InputInfo {
	pub device_name: String,
	pub sample_rate: u32,
	pub channels: u16,
}

pub struct AudioInput {
	_stream: Stream,
	samples: Consumer<f32>,
	info: InputInfo,
}

impl std::fmt::Debug for AudioInput {
	fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		formatter
			.debug_struct("AudioInput")
			.field("info", &self.info)
			.finish_non_exhaustive()
	}
}

impl AudioInput {
	pub fn open(settings: &RecordingSettings) -> Result<Self, AudioError> {
		let host = cpal::default_host();
		let device = select_device(&host, settings.input_device.as_deref())?;
		let supported = device.default_input_config()?;
		let sample_format = supported.sample_format();
		let config = supported.config();
		let capacity =
			(settings.buffer_seconds * config.sample_rate as f32) as usize * usize::from(config.channels);
		let (producer, consumer) = RingBuffer::new(capacity.max(1));

		let stream = match sample_format {
			SampleFormat::F32 => build_stream::<f32>(&device, &config, producer)?,
			SampleFormat::F64 => build_stream::<f64>(&device, &config, producer)?,
			SampleFormat::I16 => build_stream::<i16>(&device, &config, producer)?,
			SampleFormat::U16 => build_stream::<u16>(&device, &config, producer)?,
			SampleFormat::I32 => build_stream::<i32>(&device, &config, producer)?,
			SampleFormat::U32 => build_stream::<u32>(&device, &config, producer)?,
			SampleFormat::I8 => build_stream::<i8>(&device, &config, producer)?,
			SampleFormat::U8 => build_stream::<u8>(&device, &config, producer)?,
			other => return Err(AudioError::UnsupportedSampleFormat(other)),
		};

		stream.play()?;

		let info = InputInfo {
			device_name: device
				.description()
				.map(|description| description.name().to_owned())
				.unwrap_or_else(|_| device.to_string()),
			sample_rate: config.sample_rate,
			channels: config.channels,
		};

		log::info!(
			"audio input: {} — {} Hz, {} ch",
			info.device_name,
			info.sample_rate,
			info.channels
		);

		Ok(Self {
			_stream: stream,
			samples: consumer,
			info,
		})
	}

	pub fn info(&self) -> &InputInfo {
		&self.info
	}

	pub fn drain_into(&mut self, target: &mut Vec<f32>) -> usize {
		let available = self.samples.slots();

		if available == 0 {
			return 0;
		}

		match self.samples.read_chunk(available) {
			Ok(chunk) => {
				let (first, second) = chunk.as_slices();
				target.extend_from_slice(first);
				target.extend_from_slice(second);
				chunk.commit_all();

				available
			}
			Err(_) => 0,
		}
	}
}

pub fn input_device_names() -> Vec<String> {
	cpal::default_host()
		.input_devices()
		.map(|devices| {
			devices
				.filter_map(|device| {
					device
						.description()
						.ok()
						.map(|description| description.name().to_owned())
				})
				.collect()
		})
		.unwrap_or_default()
}

pub fn output_device_names() -> Vec<String> {
	cpal::default_host()
		.output_devices()
		.map(|devices| {
			devices
				.filter_map(|device| {
					device
						.description()
						.ok()
						.map(|description| description.name().to_owned())
				})
				.collect()
		})
		.unwrap_or_default()
}

fn select_device(host: &Host, preferred_name: Option<&str>) -> Result<Device, AudioError> {
	if let Some(name) = preferred_name {
		let found = host.input_devices()?.find(|device| {
			device
				.description()
				.is_ok_and(|description| description.name() == name)
		});

		match found {
			Some(device) => return Ok(device),
			None => log::warn!("input device '{name}' not found, using the default device"),
		}
	}

	host.default_input_device().ok_or(AudioError::NoInputDevice)
}

fn build_stream<T>(
	device: &Device,
	config: &StreamConfig,
	mut producer: Producer<f32>,
) -> Result<Stream, AudioError>
where
	T: SizedSample + Send + 'static,
	f32: FromSample<T>,
{
	let stream = device.build_input_stream::<T, _, _>(
		*config,
		move |input: &[T], _| {
			let writable = producer.slots().min(input.len());

			if let Ok(mut chunk) = producer.write_chunk(writable) {
				let (first, second) = chunk.as_mut_slices();
				let split = first.len();

				for (target, &sample) in first.iter_mut().zip(input) {
					*target = sample.to_sample::<f32>();
				}

				for (target, &sample) in second.iter_mut().zip(&input[split..]) {
					*target = sample.to_sample::<f32>();
				}

				chunk.commit_all();
			}
		},
		|error| log::error!("audio input error: {error}"),
		None,
	)?;

	Ok(stream)
}
