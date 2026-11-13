use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Os {
	Windows,
	MacOs,
	Linux,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Arch {
	X64,
	Arm64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Platform {
	pub os: Os,
	pub arch: Arch,
}

impl Os {
	pub const fn slug(self) -> &'static str {
		match self {
			Self::Windows => "windows",
			Self::MacOs => "macos",
			Self::Linux => "linux",
		}
	}

	pub const fn executable_extension(self) -> &'static str {
		match self {
			Self::Windows => ".exe",
			Self::MacOs | Self::Linux => "",
		}
	}
}

impl Arch {
	pub const fn slug(self) -> &'static str {
		match self {
			Self::X64 => "x64",
			Self::Arm64 => "arm64",
		}
	}
}

impl Platform {
	pub fn current() -> Option<Self> {
		let os = match std::env::consts::OS {
			"windows" => Os::Windows,
			"macos" => Os::MacOs,
			"linux" => Os::Linux,
			_ => return None,
		};

		let arch = match std::env::consts::ARCH {
			"x86_64" => Arch::X64,
			"aarch64" => Arch::Arm64,
			_ => return None,
		};

		Some(Self { os, arch })
	}

	pub fn app_asset_name(&self) -> String {
		self.asset_name("resona")
	}

	pub fn installer_asset_name(&self) -> String {
		self.asset_name("resona-installer")
	}

	fn asset_name(&self, program: &str) -> String {
		format!(
			"{program}-{}-{}{}",
			self.os.slug(),
			self.arch.slug(),
			self.os.executable_extension()
		)
	}
}

impl fmt::Display for Platform {
	fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
		write!(formatter, "{}-{}", self.os.slug(), self.arch.slug())
	}
}
