use serde::{Deserialize, Serialize};

use crate::effects::{EffectKind, EffectUnit, ParamValues};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct EffectState {
	pub kind: EffectKind,
	pub values: ParamValues,
	#[serde(default)]
	pub bypass: bool,
}

impl EffectState {
	pub fn new(kind: EffectKind) -> Self {
		Self {
			kind,
			values: kind.default_values(),
			bypass: false,
		}
	}

	pub fn build(&self, sample_rate: f32) -> Box<EffectUnit> {
		Box::new(EffectUnit::new(self.kind, &self.values, sample_rate))
	}
}
