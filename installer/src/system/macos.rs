use std::fs;
use std::io;

use crate::APP_NAME;
use crate::layout::Layout;

const BUNDLE_IDENTIFIER: &str = "dev.Resona";
const MINIMUM_SYSTEM_VERSION: &str = "11.0";

pub fn register(layout: &Layout, version: &str) -> io::Result<()> {
	let contents = layout.install_dir.join("Contents");
	let short_version = version.trim_start_matches(['v', 'V']);
	let executable = layout
		.binary
		.file_name()
		.and_then(|name| name.to_str())
		.unwrap_or("resona");

	let plist = format!(
		r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>{APP_NAME}</string>
  <key>CFBundleDisplayName</key><string>{APP_NAME}</string>
  <key>CFBundleIdentifier</key><string>{BUNDLE_IDENTIFIER}</string>
  <key>CFBundleExecutable</key><string>{executable}</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>{short_version}</string>
  <key>CFBundleVersion</key><string>{short_version}</string>
  <key>LSMinimumSystemVersion</key><string>{MINIMUM_SYSTEM_VERSION}</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>NSMicrophoneUsageDescription</key><string>{APP_NAME} records audio from your microphone.</string>
  <key>LSApplicationCategoryType</key><string>public.app-category.music</string>
</dict>
</plist>
"#
	);

	fs::create_dir_all(&contents)?;
	fs::write(contents.join("Info.plist"), plist)
}

pub fn unregister(_layout: &Layout) -> io::Result<()> {
	Ok(())
}
