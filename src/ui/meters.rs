use super::LevelMeter;
use crate::config::UiSettings;
use crate::engine::Telemetry;

const CPU_SMOOTHING: f32 = 0.85;

#[derive(Clone, Debug)]
pub struct Meters {
	pub master: [LevelMeter; 2],
	pub channels: Vec<LevelMeter>,
	pub input: LevelMeter,
	pub cpu_load: f32,
}

impl Meters {
	pub fn new(settings: &UiSettings, channels: usize) -> Self {
		let meter = LevelMeter::new(settings);

		Self {
			master: [meter; 2],
			channels: vec![meter; channels],
			input: meter,
			cpu_load: 0.0,
		}
	}

	pub fn update(&mut self, telemetry: Option<&Telemetry>, input_peak: f32, elapsed: f32) {
		let [left, right] = telemetry.map_or([0.0; 2], Telemetry::take_master_peaks);

		self.master[0].update(left, elapsed);
		self.master[1].update(right, elapsed);
		self.input.update(input_peak, elapsed);

		for (slot, meter) in self.channels.iter_mut().enumerate() {
			meter.update(
				telemetry.map_or(0.0, |telemetry| telemetry.take_channel_peak(slot)),
				elapsed,
			);
		}

		let load = telemetry.map_or(0.0, Telemetry::take_cpu_load);
		self.cpu_load = if load > self.cpu_load {
			load
		} else {
			self.cpu_load * CPU_SMOOTHING + load * (1.0 - CPU_SMOOTHING)
		};
	}

	pub fn is_animating(&self) -> bool {
		self.master
			.iter()
			.chain(&self.channels)
			.chain([&self.input])
			.any(LevelMeter::is_animating)
	}

	pub fn channel(&mut self, slot: usize) -> Option<&mut LevelMeter> {
		self.channels.get_mut(slot)
	}
}
