mod compressor;
mod delay;
mod distortion;
mod equalizer;
mod filter;
mod param;
mod parametric;
mod reverb;

use serde::{Deserialize, Serialize};

pub use compressor::Compressor;
pub use delay::Delay;
pub use distortion::Distortion;
pub use equalizer::Equalizer;
pub use filter::Filter;
pub use param::{EqBand, MAX_PARAMS, ParamSpec, ParamValues};
pub use parametric::ParametricEq;
pub use reverb::Reverb;

use crate::plugins::PluginProcessor;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EffectKind {
	Filter,
	Equalizer,
	ParametricEq,
	Compressor,
	Distortion,
	Delay,
	Reverb,
	Plugin,
}

impl EffectKind {
	pub const ALL: [Self; 7] = [
		Self::ParametricEq,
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
			Self::Equalizer => "3-band EQ",
			Self::ParametricEq => "Parametric EQ",
			Self::Compressor => "Compressor",
			Self::Distortion => "Distortion",
			Self::Delay => "Delay",
			Self::Reverb => "Reverb",
			Self::Plugin => "Plugin",
		}
	}

	pub const fn params(self) -> &'static [ParamSpec] {
		match self {
			Self::Filter => filter::PARAMS,
			Self::Equalizer => equalizer::PARAMS,
			Self::ParametricEq => parametric::PARAMS,
			Self::Compressor => compressor::PARAMS,
			Self::Distortion => distortion::PARAMS,
			Self::Delay => delay::PARAMS,
			Self::Reverb => reverb::PARAMS,
			Self::Plugin => &[],
		}
	}

	pub fn default_values(self) -> ParamValues {
		ParamValues::defaults(self.params())
	}

	pub const fn bands(self) -> &'static [EqBand] {
		match self {
			Self::Equalizer => equalizer::BANDS,
			Self::ParametricEq => parametric::BANDS,
			_ => &[],
		}
	}

	pub fn response_curve(
		self,
		values: &ParamValues,
		frequencies: &[f32],
		sample_rate: f32,
	) -> Option<Vec<f32>> {
		let values = values.sanitized(self.params());

		match self {
			Self::Equalizer => Some(equalizer::response_curve(&values, frequencies, sample_rate)),
			Self::ParametricEq => Some(parametric::response_curve(&values, frequencies, sample_rate)),
			_ => None,
		}
	}
}

#[derive(Debug)]
pub enum EffectUnit {
	Filter(Filter),
	Equalizer(Equalizer),
	ParametricEq(ParametricEq),
	Compressor(Compressor),
	Distortion(Distortion),
	Delay(Delay),
	Reverb(Reverb),
	Plugin(PluginProcessor),
	Missing,
}

impl EffectUnit {
	pub fn new(kind: EffectKind, values: &ParamValues, sample_rate: f32) -> Self {
		let mut unit = match kind {
			EffectKind::Filter => Self::Filter(Filter::new(sample_rate)),
			EffectKind::Equalizer => Self::Equalizer(Equalizer::new(sample_rate)),
			EffectKind::ParametricEq => Self::ParametricEq(ParametricEq::new(sample_rate)),
			EffectKind::Compressor => Self::Compressor(Compressor::new(sample_rate)),
			EffectKind::Distortion => Self::Distortion(Distortion::new()),
			EffectKind::Delay => Self::Delay(Delay::new(sample_rate)),
			EffectKind::Reverb => Self::Reverb(Reverb::new(sample_rate)),
			EffectKind::Plugin => Self::Missing,
		};
		unit.set_values(values);

		unit
	}

	pub fn kind(&self) -> EffectKind {
		match self {
			Self::Filter(_) => EffectKind::Filter,
			Self::Equalizer(_) => EffectKind::Equalizer,
			Self::ParametricEq(_) => EffectKind::ParametricEq,
			Self::Compressor(_) => EffectKind::Compressor,
			Self::Distortion(_) => EffectKind::Distortion,
			Self::Delay(_) => EffectKind::Delay,
			Self::Reverb(_) => EffectKind::Reverb,
			Self::Plugin(_) | Self::Missing => EffectKind::Plugin,
		}
	}

	pub fn set_values(&mut self, values: &ParamValues) {
		let values = values.sanitized(self.kind().params());

		match self {
			Self::Filter(effect) => effect.apply(&values),
			Self::Equalizer(effect) => effect.apply(&values),
			Self::ParametricEq(effect) => effect.apply(&values),
			Self::Compressor(effect) => effect.apply(&values),
			Self::Distortion(effect) => effect.apply(&values),
			Self::Delay(effect) => effect.apply(&values),
			Self::Reverb(effect) => effect.apply(&values),
			Self::Plugin(_) | Self::Missing => {}
		}
	}

	pub fn reset(&mut self) {
		match self {
			Self::Filter(effect) => effect.reset(),
			Self::Equalizer(effect) => effect.reset(),
			Self::ParametricEq(effect) => effect.reset(),
			Self::Compressor(effect) => effect.reset(),
			Self::Distortion(_) => {}
			Self::Delay(effect) => effect.reset(),
			Self::Reverb(effect) => effect.reset(),
			Self::Plugin(_) | Self::Missing => {}
		}
	}

	pub fn process(&mut self, left: &mut [f32], right: &mut [f32]) {
		match self {
			Self::Filter(effect) => effect.process(left, right),
			Self::Equalizer(effect) => effect.process(left, right),
			Self::ParametricEq(effect) => effect.process(left, right),
			Self::Compressor(effect) => effect.process(left, right),
			Self::Distortion(effect) => effect.process(left, right),
			Self::Delay(effect) => effect.process(left, right),
			Self::Reverb(effect) => effect.process(left, right),
			Self::Plugin(plugin) => plugin.process(left, right),
			Self::Missing => {}
		}
	}

	pub fn retire(&mut self) {
		if let Self::Plugin(plugin) = self {
			plugin.retire();
		}
	}
}
