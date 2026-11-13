use std::cmp::Ordering;
use std::fmt;
use std::str::FromStr;

use thiserror::Error;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Version {
	pub major: u64,
	pub minor: u64,
	pub patch: u64,
	pub prerelease: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Error)]
#[error("'{0}' is not a version like v1.2.3")]
pub struct ParseVersionError(String);

impl Version {
	pub fn is_prerelease(&self) -> bool {
		!self.prerelease.is_empty()
	}
}

impl FromStr for Version {
	type Err = ParseVersionError;

	fn from_str(text: &str) -> Result<Self, Self::Err> {
		let error = || ParseVersionError(text.to_owned());
		let trimmed = text.trim();
		let body = trimmed.strip_prefix(['v', 'V']).unwrap_or(trimmed);
		let body = body.split('+').next().unwrap_or(body);
		let (core, prerelease) = body.split_once('-').unwrap_or((body, ""));
		let mut parts = core.split('.');

		let mut number = || -> Result<u64, ParseVersionError> {
			parts.next().ok_or_else(error)?.parse().map_err(|_| error())
		};

		let version = Self {
			major: number()?,
			minor: number()?,
			patch: number()?,
			prerelease: prerelease.to_owned(),
		};

		if parts.next().is_some() {
			return Err(error());
		}

		Ok(version)
	}
}

impl Ord for Version {
	fn cmp(&self, other: &Self) -> Ordering {
		(self.major, self.minor, self.patch)
			.cmp(&(other.major, other.minor, other.patch))
			.then_with(|| match (self.is_prerelease(), other.is_prerelease()) {
				(false, false) => Ordering::Equal,
				(true, false) => Ordering::Less,
				(false, true) => Ordering::Greater,
				(true, true) => self.prerelease.cmp(&other.prerelease),
			})
	}
}

impl PartialOrd for Version {
	fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
		Some(self.cmp(other))
	}
}

impl fmt::Display for Version {
	fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
		write!(formatter, "v{}.{}.{}", self.major, self.minor, self.patch)?;

		if self.is_prerelease() {
			write!(formatter, "-{}", self.prerelease)?;
		}

		Ok(())
	}
}

pub fn is_newer(candidate: &str, installed: &str) -> bool {
	match (candidate.parse::<Version>(), installed.parse::<Version>()) {
		(Ok(candidate), Ok(installed)) => candidate > installed,
		_ => candidate.trim() != installed.trim(),
	}
}
