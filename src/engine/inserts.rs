use crate::effects::{EffectUnit, ParamValues};

pub const MAX_INSERTS: usize = 8;

#[derive(Debug, Default)]
pub struct InsertChain {
	units: [Option<Box<EffectUnit>>; MAX_INSERTS],
	bypass: [bool; MAX_INSERTS],
}

impl InsertChain {
	pub fn replace(&mut self, index: usize, unit: Option<Box<EffectUnit>>) -> Option<Box<EffectUnit>> {
		let slot = self.units.get_mut(index)?;

		if let Some(bypass) = self.bypass.get_mut(index) {
			*bypass = false;
		}

		std::mem::replace(slot, unit)
	}

	pub fn take_all(&mut self) -> impl Iterator<Item = Box<EffectUnit>> + '_ {
		self.units.iter_mut().filter_map(Option::take)
	}

	pub fn set_values(&mut self, index: usize, values: &ParamValues) {
		if let Some(Some(unit)) = self.units.get_mut(index) {
			unit.set_values(values);
		}
	}

	pub fn set_bypass(&mut self, index: usize, bypass: bool) {
		if let Some(slot) = self.bypass.get_mut(index) {
			*slot = bypass;
		}
	}

	pub fn is_empty(&self) -> bool {
		self.units.iter().all(Option::is_none)
	}

	pub fn process(&mut self, left: &mut [f32], right: &mut [f32]) {
		for (unit, &bypass) in self.units.iter_mut().zip(&self.bypass) {
			if let Some(unit) = unit
				&& !bypass
			{
				unit.process(left, right);
			}
		}
	}
}
