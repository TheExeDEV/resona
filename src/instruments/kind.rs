use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum InstrumentKind {
	Synth,
	Kick,
	Snare,
	HiHat,
	Clap,
	Sampler,
}

impl InstrumentKind {
	pub const ALL: [Self; 6] = [
		Self::Synth,
		Self::Kick,
		Self::Snare,
		Self::HiHat,
		Self::Clap,
		Self::Sampler,
	];

	pub const fn label(self) -> &'static str {
		match self {
			Self::Synth => "Synth",
			Self::Kick => "Kick",
			Self::Snare => "Snare",
			Self::HiHat => "Hi-hat",
			Self::Clap => "Clap",
			Self::Sampler => "Sampler",
		}
	}

	pub const fn is_drum(self) -> bool {
		matches!(self, Self::Kick | Self::Snare | Self::HiHat | Self::Clap)
	}

	pub const fn is_melodic(self) -> bool {
		matches!(self, Self::Synth | Self::Sampler)
	}
}
