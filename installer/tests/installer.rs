use resona_installer::actions::Status;
use resona_installer::cli::{self, Command, Invocation};
use resona_installer::github::Release;
use resona_installer::platform::{Arch, Os, Platform};
use resona_installer::version::{Version, is_newer};

fn arguments(text: &str) -> Vec<String> {
	text.split_whitespace().map(str::to_owned).collect()
}

#[test]
fn versions_parse_with_and_without_prefix() {
	let version: Version = "v1.2.3".parse().unwrap();

	assert_eq!((version.major, version.minor, version.patch), (1, 2, 3));
	assert_eq!("1.2.3".parse::<Version>().unwrap(), version);
	assert_eq!(version.to_string(), "v1.2.3");
	assert_eq!("v2.0.0-beta.1".parse::<Version>().unwrap().prerelease, "beta.1");
	assert_eq!("v1.0.0+build.5".parse::<Version>().unwrap().to_string(), "v1.0.0");
}

#[test]
fn invalid_versions_are_rejected() {
	for text in ["", "v1", "v1.2", "1.2.3.4", "v1.x.3", "latest"] {
		assert!(text.parse::<Version>().is_err(), "{text}");
	}
}

#[test]
fn versions_order_semantically() {
	let parse = |text: &str| text.parse::<Version>().unwrap();

	assert!(parse("v0.10.0") > parse("v0.9.9"));
	assert!(parse("v1.0.0") > parse("v1.0.0-rc.1"));
	assert!(parse("v1.0.0-rc.2") > parse("v1.0.0-rc.1"));
	assert!(is_newer("v0.2.0", "v0.1.9"));
	assert!(!is_newer("v0.1.0", "v0.1.0"));
	assert!(!is_newer("v0.1.0", "v0.2.0"));
	assert!(is_newer("nightly-2", "nightly-1"));
}

#[test]
fn asset_names_match_release_workflow() {
	let windows = Platform {
		os: Os::Windows,
		arch: Arch::X64,
	};
	let mac = Platform {
		os: Os::MacOs,
		arch: Arch::Arm64,
	};
	let linux = Platform {
		os: Os::Linux,
		arch: Arch::Arm64,
	};

	assert_eq!(windows.app_asset_name(), "resona-windows-x64.exe");
	assert_eq!(windows.installer_asset_name(), "resona-installer-windows-x64.exe");
	assert_eq!(mac.app_asset_name(), "resona-macos-arm64");
	assert_eq!(linux.app_asset_name(), "resona-linux-arm64");
	assert_eq!(linux.to_string(), "linux-arm64");
}

#[test]
fn current_platform_is_detected() {
	assert!(Platform::current().is_some());
}

#[test]
fn release_json_is_read_and_assets_are_found() {
	let json = r#"{
		"tag_name": "v0.2.0",
		"name": "Resona v0.2.0",
		"html_url": "https://github.com/TheExeDEV/resona/releases/tag/v0.2.0",
		"draft": false,
		"assets": [
			{
				"url": "https://api.github.com/repos/TheExeDEV/resona/releases/assets/1",
				"id": 1,
				"name": "resona-linux-x64",
				"size": 1048576,
				"browser_download_url": "https://github.com/TheExeDEV/resona/releases/download/v0.2.0/resona-linux-x64",
				"uploader": { "login": "TheExeDEV" }
			},
			{
				"url": "https://api.github.com/repos/TheExeDEV/resona/releases/assets/2",
				"id": 2,
				"name": "resona-windows-x64.exe",
				"size": 2048
			}
		]
	}"#;

	let release: Release = serde_json::from_str(json).unwrap();

	assert_eq!(release.tag_name, "v0.2.0");
	assert_eq!(release.asset("resona-windows-x64.exe").unwrap().size, 2048);
	assert!(release.asset("resona-macos-arm64").is_none());
}

#[test]
fn status_reports_available_updates() {
	let platform = Platform::current().unwrap();
	let status = |installed: Option<&str>, latest: Option<&str>| Status {
		platform,
		installed: installed.map(str::to_owned),
		latest: latest.map(str::to_owned),
		latest_error: None,
	};

	assert!(status(Some("v0.1.0"), Some("v0.2.0")).update_available());
	assert!(!status(Some("v0.2.0"), Some("v0.2.0")).update_available());
	assert!(!status(None, Some("v0.2.0")).update_available());
	assert!(!status(Some("v0.2.0"), None).update_available());
}

#[test]
fn no_arguments_open_the_window() {
	assert_eq!(cli::parse(Vec::new()).unwrap(), Invocation::Window(None));
}

#[test]
fn commands_are_parsed() {
	assert_eq!(
		cli::parse(arguments("install --version v0.3.0")).unwrap(),
		Invocation::Command(Command::Install {
			version: Some("v0.3.0".to_owned())
		})
	);
	assert_eq!(
		cli::parse(arguments("update")).unwrap(),
		Invocation::Command(Command::Update)
	);
	assert_eq!(
		cli::parse(arguments("uninstall --purge")).unwrap(),
		Invocation::Command(Command::Uninstall { purge: true })
	);
	assert_eq!(
		cli::parse(arguments("--gui uninstall")).unwrap(),
		Invocation::Window(Some(Command::Uninstall { purge: false }))
	);
	assert_eq!(cli::parse(arguments("--help")).unwrap(), Invocation::Help);
}

#[test]
fn bad_arguments_are_reported() {
	assert!(cli::parse(arguments("install --version")).is_err());
	assert!(cli::parse(arguments("reinstall")).is_err());
	assert!(cli::parse(arguments("install update")).is_err());
}
