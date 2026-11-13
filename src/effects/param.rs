use serde::{Deserialize, Serialize};

pub const MAX_PARAMS: usize = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EqBand {
	pub label: &'static str,
	pub frequency: usize,
	pub gain: Option<usize>,
	pub q: Option<usize>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ParamSpec {
	pub name: &'static str,
	pub min: f32,
	pub max: f32,
	pub default: f32,
	pub unit: &'static str,
	pub logarithmic: bool,
	pub choices: &'static [&'static str],
}

impl ParamSpec {
	pub const fn linear(name: &'static str, min: f32, max: f32, default: f32, unit: &'static str) -> Self {
		Self {
			name,
			min,
			max,
			default,
			unit,
			logarithmic: false,
			choices: &[],
		}
	}

	pub const fn logarithmic(
		name: &'static str,
		min: f32,
		max: f32,
		default: f32,
		unit: &'static str,
	) -> Self {
		Self {
			name,
			min,
			max,
			default,
			unit,
			logarithmic: true,
			choices: &[],
		}
	}

	pub const fn choice(name: &'static str, choices: &'static [&'static str], default: usize) -> Self {
		Self {
			name,
			min: 0.0,
			max: (choices.len() - 1) as f32,
			default: default as f32,
			unit: "",
			logarithmic: false,
			choices,
		}
	}

	pub fn clamp(&self, value: f32) -> f32 {
		if !value.is_finite() {
			return self.default;
		}

		let value = value.clamp(self.min, self.max);

		if self.choices.is_empty() {
			value
		} else {
			value.round()
		}
	}
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(from = "Vec<f32>", into = "Vec<f32>")]
pub struct ParamValues([f32; MAX_PARAMS]);

impl From<Vec<f32>> for ParamValues {
	fn from(values: Vec<f32>) -> Self {
		let mut array = [0.0; MAX_PARAMS];

		for (slot, value) in array.iter_mut().zip(values) {
			*slot = value;
		}

		Self(array)
	}
}

impl From<ParamValues> for Vec<f32> {
	fn from(values: ParamValues) -> Self {
		values.0.to_vec()
	}
}

impl ParamValues {
	pub fn defaults(specs: &[ParamSpec]) -> Self {
		let mut values = [0.0; MAX_PARAMS];

		for (value, spec) in values.iter_mut().zip(specs) {
			*value = spec.default;
		}

		Self(values)
	}

	pub fn get(&self, index: usize) -> f32 {
		self.0.get(index).copied().unwrap_or(0.0)
	}

	pub fn set(&mut self, index: usize, value: f32) {
		if let Some(slot) = self.0.get_mut(index) {
			*slot = value;
		}
	}

	pub fn sanitized(mut self, specs: &[ParamSpec]) -> Self {
		for (value, spec) in self.0.iter_mut().zip(specs) {
			*value = spec.clamp(*value);
		}

		self
	}
}
