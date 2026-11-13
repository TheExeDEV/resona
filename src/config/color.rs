use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Rgb {
	pub red: u8,
	pub green: u8,
	pub blue: u8,
}

#[derive(Clone, Debug, PartialEq, Eq, Error)]
#[error("'{0}' is not a color, write it as '#RRGGBB'")]
pub struct ParseColorError(String);

impl Rgb {
	pub const fn new(red: u8, green: u8, blue: u8) -> Self {
		Self { red, green, blue }
	}
}

impl FromStr for Rgb {
	type Err = ParseColorError;

	fn from_str(text: &str) -> Result<Self, Self::Err> {
		let error = || ParseColorError(text.to_owned());
		let digits = text.trim().strip_prefix('#').ok_or_else(error)?;

		if digits.len() != 6 || !digits.is_ascii() {
			return Err(error());
		}

		let channel =
			|range: std::ops::Range<usize>| u8::from_str_radix(&digits[range], 16).map_err(|_| error());

		Ok(Self::new(channel(0..2)?, channel(2..4)?, channel(4..6)?))
	}
}

impl fmt::Display for Rgb {
	fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
		write!(formatter, "#{:02X}{:02X}{:02X}", self.red, self.green, self.blue)
	}
}

impl TryFrom<String> for Rgb {
	type Error = ParseColorError;

	fn try_from(text: String) -> Result<Self, Self::Error> {
		text.parse()
	}
}

impl From<Rgb> for String {
	fn from(color: Rgb) -> Self {
		color.to_string()
	}
}
