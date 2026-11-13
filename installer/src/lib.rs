pub mod actions;
pub mod cli;
pub mod github;
pub mod layout;
pub mod platform;
pub mod system;
pub mod ui;
pub mod version;

pub const APP_NAME: &str = "Resona";
pub const REPOSITORY: &str = "TheExeDEV/resona";
pub const REPOSITORY_ENV: &str = "RESONA_REPOSITORY";

pub fn repository() -> String {
	std::env::var(REPOSITORY_ENV).unwrap_or_else(|_| REPOSITORY.to_owned())
}
