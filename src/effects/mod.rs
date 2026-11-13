mod compressor;
mod delay;
mod distortion;
mod equalizer;
mod filter;
mod param;
mod reverb;

use serde::{Deserialize, Serialize};

pub use compressor::Compressor;
pub use delay::Delay;
pub use distortion::Distortion;
pub use equalizer::Equalizer;
pub use filter::Filter;
pub use param::{MAX_PARAMS, ParamSpec, ParamValues};
pub use reverb::Reverb;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EffectKind {
	Filter,
	Equalizer,
	Compressor,
	Distortion,
	Delay,
	Reverb,
}

impl EffectKind {
	pub const ALL: [Self; 6] = [
		Self::Filter,
		Self::Equalizer,
		Self::Compressor,
		Self::Distortion,
		Self::Delay,
		Self::Reverb,
	];

	pub const fn label(self) -> &'static str {
		match self {
			Self::Filter => "Filter",
			Self::Equalizer => "Equalizer",
			Self::Compressor => "Compressor",
			Self::Distortion => "Distortion",
			Self::Delay => "Delay",
			Self::Reverb => "Reverb",
		}
	}

	pub const fn params(self) -> &'static [ParamSpec] {
		match self {
			Self::Filter => filter::PARAMS,
			Self::Equalizer => equalizer::PARAMS,
			Self::Compressor => compressor::PARAMS,
			Self::Distortion => distortion::PARAMS,
			Self::Delay => delay::PARAMS,
			Self::Reverb => reverb::PARAMS,
		}
	}

	pub fn default_values(self) -> ParamValues {
		ParamValues::defaults(self.params())
	}
}

#[derive(Clone, Debug)]
pub enum EffectUnit {
	Filter(Filter),
	Equalizer(Equalizer),
	Compressor(Compressor),
	Distortion(Distortion),
	Delay(Delay),
	Reverb(Reverb),
}

impl EffectUnit {
	pub fn new(kind: EffectKind, values: &ParamValues, sample_rate: f32) -> Self {
		let mut unit = match kind {
			EffectKind::Filter => Self::Filter(Filter::new(sample_rate)),
			EffectKind::Equalizer => Self::Equalizer(Equalizer::new(sample_rate)),
			EffectKind::Compressor => Self::Compressor(Compressor::new(sample_rate)),
			EffectKind::Distortion => Self::Distortion(Distortion::new()),
			EffectKind::Delay => Self::Delay(Delay::new(sample_rate)),
			EffectKind::Reverb => Self::Reverb(Reverb::new(sample_rate)),
		};
		unit.set_values(values);

		unit
	}

	pub fn kind(&self) -> EffectKind {
		match self {
			Self::Filter(_) => EffectKind::Filter,
			Self::Equalizer(_) => EffectKind::Equalizer,
			Self::Compressor(_) => EffectKind::Compressor,
			Self::Distortion(_) => EffectKind::Distortion,
			Self::Delay(_) => EffectKind::Delay,
			Self::Reverb(_) => EffectKind::Reverb,
		}
	}

	pub fn set_values(&mut self, values: &ParamValues) {
		let values = values.sanitized(self.kind().params());

		match self {
			Self::Filter(effect) => effect.apply(&values),
			Self::Equalizer(effect) => effect.apply(&values),
			Self::Compressor(effect) => effect.apply(&values),
			Self::Distortion(effect) => effect.apply(&values),
			Self::Delay(effect) => effect.apply(&values),
			Self::Reverb(effect) => effect.apply(&values),
		}
	}

	pub fn reset(&mut self) {
		match self {
			Self::Filter(effect) => effect.reset(),
			Self::Equalizer(effect) => effect.reset(),
			Self::Compressor(effect) => effect.reset(),
			Self::Distortion(_) => {}
			Self::Delay(effect) => effect.reset(),
			Self::Reverb(effect) => effect.reset(),
		}
	}

	pub fn process(&mut self, left: &mut [f32], right: &mut [f32]) {
		match self {
			Self::Filter(effect) => effect.process(left, right),
			Self::Equalizer(effect) => effect.process(left, right),
			Self::Compressor(effect) => effect.process(left, right),
			Self::Distortion(effect) => effect.process(left, right),
			Self::Delay(effect) => effect.process(left, right),
			Self::Reverb(effect) => effect.process(left, right),
		}
	}
}
