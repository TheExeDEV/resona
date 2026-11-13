#!/usr/bin/env sh
set -eu

REPOSITORY="${RESONA_REPOSITORY:-TheExeDEV/resona}"
APP_NAME="Resona"
BINARY_NAME="resona"
API_URL="https://api.github.com/repos/$REPOSITORY"

usage() {
	cat <<EOF
$APP_NAME installer for Linux and macOS

usage: install.sh [command] [options]

commands:
  install      download and install the latest release (default)
  update       update an existing installation to the latest release
  uninstall    remove $APP_NAME from this device
  status       show the installed and the latest version

options:
  --version <tag>   install a specific release, for example v0.2.0
  --purge           with uninstall, also delete settings
  -h, --help        show this help

environment:
  RESONA_ACTION     command to run when piped into sh
  RESONA_PREFIX     install prefix on Linux (default: \$HOME/.local)
  GITHUB_TOKEN      token for private repositories (gh CLI is used if present)
EOF
}

say() {
	printf '%s\n' "$*"
}

fail() {
	printf 'error: %s\n' "$*" >&2
	exit 1
}

need() {
	command -v "$1" >/dev/null 2>&1
}

detect_platform() {
	case "$(uname -s)" in
		Linux) os="linux" ;;
		Darwin) os="macos" ;;
		*) fail "unsupported system $(uname -s); use install.ps1 on Windows" ;;
	esac

	case "$(uname -m)" in
		x86_64 | amd64) arch="x64" ;;
		arm64 | aarch64) arch="arm64" ;;
		*) fail "unsupported architecture $(uname -m)" ;;
	esac

	if [ "$os" = "macos" ] && [ "$arch" = "x64" ] && [ "$(sysctl -in sysctl.proc_translated 2>/dev/null || echo 0)" = "1" ]; then
		arch="arm64"
	fi

	asset="$BINARY_NAME-$os-$arch"
}

detect_paths() {
	if [ "$os" = "macos" ]; then
		app_dir="$HOME/Applications/$APP_NAME.app"
		binary_path="$app_dir/Contents/MacOS/$BINARY_NAME"
		version_file="$app_dir/Contents/Resources/version"
		settings_dir="$HOME/Library/Application Support/dev.$APP_NAME"
		link_path="$HOME/.local/bin/$BINARY_NAME"
	else
		prefix="${RESONA_PREFIX:-$HOME/.local}"
		data_dir="$prefix/share/$BINARY_NAME"
		binary_path="$data_dir/$BINARY_NAME"
		version_file="$data_dir/version"
		settings_dir="${XDG_CONFIG_HOME:-$HOME/.config}/$BINARY_NAME"
		link_path="$prefix/bin/$BINARY_NAME"
		desktop_file="$prefix/share/applications/$BINARY_NAME.desktop"
	fi
}

resolve_token() {
	token="${GITHUB_TOKEN:-${GH_TOKEN:-}}"

	if [ -z "$token" ] && need gh; then
		token="$(gh auth token 2>/dev/null || true)"
	fi
}

fetch() {
	accept="$1"
	url="$2"
	output="$3"

	if need curl; then
		if [ -n "$token" ]; then
			curl -fsSL -H "Accept: $accept" -H "Authorization: Bearer $token" -o "$output" "$url"
		else
			curl -fsSL -H "Accept: $accept" -o "$output" "$url"
		fi
	elif need wget; then
		if [ -n "$token" ]; then
			wget -q --header="Accept: $accept" --header="Authorization: Bearer $token" -O "$output" "$url"
		else
			wget -q --header="Accept: $accept" -O "$output" "$url"
		fi
	else
		fail "curl or wget is required"
	fi
}

fetch_release() {
	if [ -n "$requested_version" ]; then
		release_url="$API_URL/releases/tags/$requested_version"
	else
		release_url="$API_URL/releases/latest"
	fi

	release_json="$work_dir/release.json"

	fetch "application/vnd.github+json" "$release_url" "$release_json" ||
		fail "cannot read releases of $REPOSITORY (private repository? set GITHUB_TOKEN or run 'gh auth login')"

	flat_json="$(tr -d '\n\r' < "$release_json" | tr '{},' '\n\n\n')"

	latest_version="$(printf '%s\n' "$flat_json" |
		sed -n 's/^[[:space:]]*"tag_name"[[:space:]]*:[[:space:]]*"\([^"]*\)".*/\1/p' | head -n 1)"

	asset_url="$(printf '%s\n' "$flat_json" | awk -v wanted="$asset" '
		/"url"[[:space:]]*:/ && /\/releases\/assets\// {
			url = $0
			sub(/^[^:]*:[[:space:]]*"/, "", url)
			sub(/".*$/, "", url)
		}
		/"name"[[:space:]]*:/ {
			name = $0
			sub(/^[^:]*:[[:space:]]*"/, "", name)
			sub(/".*$/, "", name)
			if (name == wanted && url != "") { print url; exit }
		}
	')"

	[ -n "$latest_version" ] || fail "release information is incomplete"
	[ -n "$asset_url" ] || fail "release $latest_version has no build for $os-$arch ($asset)"
}

installed_version() {
	if [ -f "$version_file" ]; then
		cat "$version_file"
	fi
}

write_macos_bundle() {
	mkdir -p "$app_dir/Contents/MacOS" "$app_dir/Contents/Resources"

	cat > "$app_dir/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>$APP_NAME</string>
  <key>CFBundleDisplayName</key><string>$APP_NAME</string>
  <key>CFBundleIdentifier</key><string>dev.$APP_NAME</string>
  <key>CFBundleExecutable</key><string>$BINARY_NAME</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>${latest_version#v}</string>
  <key>CFBundleVersion</key><string>${latest_version#v}</string>
  <key>LSMinimumSystemVersion</key><string>11.0</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>NSMicrophoneUsageDescription</key><string>$APP_NAME records audio from your microphone.</string>
  <key>LSApplicationCategoryType</key><string>public.app-category.music</string>
</dict>
</plist>
EOF
}

write_linux_desktop_entry() {
	mkdir -p "$(dirname "$desktop_file")"

	cat > "$desktop_file" <<EOF
[Desktop Entry]
Type=Application
Name=$APP_NAME
GenericName=Digital Audio Workstation
Comment=Record, create and edit sound
Exec=$binary_path
Icon=audio-x-generic
Terminal=false
Categories=AudioVideo;Audio;Music;Recorder;Sequencer;
StartupWMClass=$BINARY_NAME
EOF

	if need update-desktop-database; then
		update-desktop-database "$(dirname "$desktop_file")" >/dev/null 2>&1 || true
	fi
}

ensure_not_running() {
	if need pgrep && pgrep -x "$BINARY_NAME" >/dev/null 2>&1; then
		fail "$APP_NAME is running; close it and try again"
	fi
}

install_release() {
	fetch_release

	current="$(installed_version)"

	if [ "$current" = "$latest_version" ]; then
		say "$APP_NAME $current is already installed"
		return
	fi

	ensure_not_running
	say "Downloading $APP_NAME $latest_version for $os-$arch"

	download="$work_dir/$asset"
	fetch "application/octet-stream" "$asset_url" "$download" || fail "download failed"
	[ -s "$download" ] || fail "downloaded file is empty"

	if [ "$os" = "macos" ]; then
		write_macos_bundle
	else
		mkdir -p "$(dirname "$binary_path")"
		write_linux_desktop_entry
	fi

	install -m 755 "$download" "$binary_path.new"
	mv -f "$binary_path.new" "$binary_path"
	printf '%s\n' "$latest_version" > "$version_file"

	mkdir -p "$(dirname "$link_path")"
	ln -sf "$binary_path" "$link_path"

	if [ -n "$current" ]; then
		say "$APP_NAME updated from $current to $latest_version"
	else
		say "$APP_NAME $latest_version installed"
	fi

	case ":$PATH:" in
		*":$(dirname "$link_path"):"*) ;;
		*) say "Add $(dirname "$link_path") to PATH to run '$BINARY_NAME' from a terminal" ;;
	esac
}

update_release() {
	[ -n "$(installed_version)" ] || fail "$APP_NAME is not installed; run 'install' first"
	install_release
}

uninstall_release() {
	[ -n "$(installed_version)" ] || [ -e "$binary_path" ] || fail "$APP_NAME is not installed"
	ensure_not_running

	if [ "$os" = "macos" ]; then
		rm -rf "$app_dir"
	else
		rm -rf "$data_dir"
		rm -f "$desktop_file"
	fi

	if [ -L "$link_path" ]; then
		rm -f "$link_path"
	fi

	if [ "$purge" = "true" ]; then
		rm -rf "$settings_dir"
		say "Settings removed"
	fi

	say "$APP_NAME removed"
}

show_status() {
	current="$(installed_version)"
	say "Platform:  $os-$arch"
	say "Installed: ${current:-none}"

	if fetch_release 2>/dev/null; then
		say "Latest:    $latest_version"
	else
		say "Latest:    unavailable"
	fi
}

action="${RESONA_ACTION:-install}"
requested_version=""
purge="false"

while [ $# -gt 0 ]; do
	case "$1" in
		install | update | uninstall | status) action="$1" ;;
		--version)
			[ $# -ge 2 ] || fail "--version needs a tag"
			requested_version="$2"
			shift
			;;
		--purge) purge="true" ;;
		-h | --help) usage; exit 0 ;;
		*) usage; exit 1 ;;
	esac
	shift
done

detect_platform
detect_paths
resolve_token

work_dir="$(mktemp -d)"
trap 'rm -rf "$work_dir"' EXIT INT TERM

case "$action" in
	install) install_release ;;
	update) update_release ;;
	uninstall) uninstall_release ;;
	status) show_status ;;
	*) usage; exit 1 ;;
esac
