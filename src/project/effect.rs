use std::sync::{Arc, OnceLock};

use serde::{Deserialize, Serialize};

use crate::effects::{EffectKind, EffectUnit, ParamValues};
use crate::plugins::{PluginInstance, PluginReference};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EffectState {
	pub kind: EffectKind,
	pub values: ParamValues,
	#[serde(default)]
	pub bypass: bool,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub plugin: Option<PluginReference>,
	#[serde(skip)]
	runtime: PluginRuntime,
}

#[derive(Clone, Debug, Default)]
struct PluginRuntime(Arc<OnceLock<Result<PluginInstance, String>>>);

impl PartialEq for PluginRuntime {
	fn eq(&self, _other: &Self) -> bool {
		true
	}
}

impl EffectState {
	pub fn new(kind: EffectKind) -> Self {
		Self {
			kind,
			values: kind.default_values(),
			bypass: false,
			plugin: None,
			runtime: PluginRuntime::default(),
		}
	}

	pub fn from_plugin(reference: PluginReference) -> Self {
		Self {
			plugin: Some(reference),
			..Self::new(EffectKind::Plugin)
		}
	}

	pub fn label(&self) -> &str {
		self.plugin
			.as_ref()
			.map_or(self.kind.label(), |plugin| plugin.name.as_str())
	}

	pub fn plugin_instance(&self, sample_rate: f32) -> Result<&PluginInstance, &str> {
		let Some(reference) = &self.plugin else {
			return Err("this effect is not a plugin");
		};

		self.runtime
			.0
			.get_or_init(|| PluginInstance::load(reference, sample_rate).map_err(|error| error.to_string()))
			.as_ref()
			.map_err(String::as_str)
	}

	pub fn loaded_plugin(&self) -> Option<&PluginInstance> {
		self.runtime.0.get().and_then(|loaded| loaded.as_ref().ok())
	}

	pub fn build(&self, sample_rate: f32) -> Box<EffectUnit> {
		let unit = match self.kind {
			EffectKind::Plugin => match self.plugin_instance(sample_rate) {
				Ok(instance) => EffectUnit::Plugin(instance.processor()),
				Err(error) => {
					log::warn!("{error}");

					EffectUnit::Missing
				}
			},
			kind => EffectUnit::new(kind, &self.values, sample_rate),
		};

		Box::new(unit)
	}
}
