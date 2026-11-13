use std::fs::File;
use std::io::{self, Read, Write};
use std::path::Path;
use std::process::Command;
use std::time::Duration;

use serde::Deserialize;
use thiserror::Error;

const API_ROOT: &str = "https://api.github.com/repos";
const JSON_MEDIA_TYPE: &str = "application/vnd.github+json";
const BINARY_MEDIA_TYPE: &str = "application/octet-stream";
const USER_AGENT: &str = concat!("resona-installer/", env!("CARGO_PKG_VERSION"));
const TOKEN_VARIABLES: [&str; 2] = ["GITHUB_TOKEN", "GH_TOKEN"];
const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);
const DOWNLOAD_CHUNK_BYTES: usize = 64 * 1024;
const DOWNLOAD_SIZE_SLACK_BYTES: u64 = 1024 * 1024;

#[derive(Debug, Error)]
pub enum GitHubError {
	#[error("cannot reach GitHub: {0}")]
	Http(#[from] ureq::Error),

	#[error(
		"no release found in {repository}; for a private repository set GITHUB_TOKEN or run 'gh auth login'"
	)]
	NotFound { repository: String },

	#[error("cannot write the download: {0}")]
	Io(#[from] io::Error),

	#[error("the download is incomplete ({received} of {expected} bytes)")]
	Incomplete { received: u64, expected: u64 },
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Release {
	pub tag_name: String,
	#[serde(default)]
	pub name: Option<String>,
	#[serde(default)]
	pub html_url: String,
	#[serde(default)]
	pub assets: Vec<Asset>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Asset {
	pub name: String,
	pub url: String,
	#[serde(default)]
	pub browser_download_url: String,
	#[serde(default)]
	pub size: u64,
}

impl Release {
	pub fn asset(&self, name: &str) -> Option<&Asset> {
		self.assets.iter().find(|asset| asset.name == name)
	}
}

#[derive(Debug)]
pub struct GitHubClient {
	repository: String,
	token: Option<String>,
	agent: ureq::Agent,
}

impl GitHubClient {
	pub fn new(repository: impl Into<String>) -> Self {
		let agent = ureq::Agent::config_builder()
			.timeout_connect(Some(REQUEST_TIMEOUT))
			.timeout_recv_response(Some(REQUEST_TIMEOUT))
			.build()
			.into();

		Self {
			repository: repository.into(),
			token: resolve_token(),
			agent,
		}
	}

	pub fn has_token(&self) -> bool {
		self.token.is_some()
	}

	pub fn release(&self, tag: Option<&str>) -> Result<Release, GitHubError> {
		let url = match tag {
			Some(tag) => format!("{API_ROOT}/{}/releases/tags/{tag}", self.repository),
			None => format!("{API_ROOT}/{}/releases/latest", self.repository),
		};

		match self.get(&url, JSON_MEDIA_TYPE).call() {
			Ok(mut response) => Ok(response.body_mut().read_json::<Release>()?),
			Err(ureq::Error::StatusCode(404)) => Err(GitHubError::NotFound {
				repository: self.repository.clone(),
			}),
			Err(error) => Err(error.into()),
		}
	}

	pub fn download(
		&self,
		asset: &Asset,
		destination: &Path,
		mut progress: impl FnMut(u64, u64),
	) -> Result<(), GitHubError> {
		let mut response = self.get(&asset.url, BINARY_MEDIA_TYPE).call()?;
		let limit = asset.size.saturating_add(DOWNLOAD_SIZE_SLACK_BYTES);
		let mut reader = response.body_mut().with_config().limit(limit).reader();
		let mut file = File::create(destination)?;
		let mut buffer = vec![0u8; DOWNLOAD_CHUNK_BYTES];
		let mut received = 0u64;

		loop {
			let read = reader.read(&mut buffer)?;

			if read == 0 {
				break;
			}

			file.write_all(&buffer[..read])?;
			received += read as u64;
			progress(received, asset.size);
		}

		file.sync_all()?;

		if asset.size > 0 && received != asset.size {
			return Err(GitHubError::Incomplete {
				received,
				expected: asset.size,
			});
		}

		Ok(())
	}

	fn get(&self, url: &str, accept: &str) -> ureq::RequestBuilder<ureq::typestate::WithoutBody> {
		let request = self
			.agent
			.get(url)
			.header("Accept", accept)
			.header("User-Agent", USER_AGENT)
			.header("X-GitHub-Api-Version", "2022-11-28");

		match &self.token {
			Some(token) => request.header("Authorization", format!("Bearer {token}")),
			None => request,
		}
	}
}

fn resolve_token() -> Option<String> {
	TOKEN_VARIABLES
		.iter()
		.find_map(|name| std::env::var(name).ok().filter(|value| !value.trim().is_empty()))
		.or_else(token_from_gh)
}

fn token_from_gh() -> Option<String> {
	let output = Command::new("gh").args(["auth", "token"]).output().ok()?;

	if !output.status.success() {
		return None;
	}

	let token = String::from_utf8(output.stdout).ok()?.trim().to_owned();

	(!token.is_empty()).then_some(token)
}
