[CmdletBinding()]
param(
	[ValidateSet('install', 'update', 'uninstall', 'status')]
	[string]$Action = $(if ($env:RESONA_ACTION) { $env:RESONA_ACTION } else { 'install' }),
	[string]$Version = '',
	[switch]$Desktop,
	[switch]$Purge
)

$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12

$Repository = if ($env:RESONA_REPOSITORY) { $env:RESONA_REPOSITORY } else { 'TheExeDEV/resona' }
$AppName = 'Resona'
$BinaryName = 'resona.exe'
$ApiUrl = "https://api.github.com/repos/$Repository"
$InstallDir = Join-Path $env:LOCALAPPDATA "Programs\$AppName"
$BinaryPath = Join-Path $InstallDir $BinaryName
$VersionFile = Join-Path $InstallDir 'version'
$UninstallScript = Join-Path $InstallDir 'uninstall.ps1'
$SettingsDir = Join-Path $env:APPDATA $AppName
$StartMenuShortcut = Join-Path ([Environment]::GetFolderPath('Programs')) "$AppName.lnk"
$DesktopShortcut = Join-Path ([Environment]::GetFolderPath('Desktop')) "$AppName.lnk"
$UninstallKey = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\$AppName"

function Get-Architecture {
	$machine = if ($env:PROCESSOR_ARCHITEW6432) { $env:PROCESSOR_ARCHITEW6432 } else { $env:PROCESSOR_ARCHITECTURE }

	switch ($machine) {
		'AMD64' { 'x64' }
		'ARM64' { 'arm64' }
		default { throw "Unsupported architecture: $machine" }
	}
}

function Get-Token {
	if ($env:GITHUB_TOKEN) { return $env:GITHUB_TOKEN }
	if ($env:GH_TOKEN) { return $env:GH_TOKEN }

	if (Get-Command gh -ErrorAction SilentlyContinue) {
		$token = & gh auth token 2>$null
		if ($LASTEXITCODE -eq 0 -and $token) { return $token.Trim() }
	}

	return $null
}

function Get-Headers([string]$Accept) {
	$headers = @{ 'Accept' = $Accept; 'User-Agent' = "$AppName-installer" }
	$token = Get-Token

	if ($token) { $headers['Authorization'] = "Bearer $token" }

	return $headers
}

function Get-Release {
	$url = if ($Version) { "$ApiUrl/releases/tags/$Version" } else { "$ApiUrl/releases/latest" }

	try {
		return Invoke-RestMethod -Uri $url -Headers (Get-Headers 'application/vnd.github+json')
	}
	catch {
		throw "Cannot read releases of $Repository. For a private repository set GITHUB_TOKEN or run 'gh auth login'."
	}
}

function Get-InstalledVersion {
	if (Test-Path $VersionFile) { return (Get-Content $VersionFile -Raw).Trim() }
	return $null
}

function Assert-NotRunning {
	$running = Get-Process -Name ([IO.Path]::GetFileNameWithoutExtension($BinaryName)) -ErrorAction SilentlyContinue |
		Where-Object { $_.Path -eq $BinaryPath }

	if ($running) { throw "$AppName is running. Close it and try again." }
}

function New-Shortcut([string]$Path) {
	$shell = New-Object -ComObject WScript.Shell
	$shortcut = $shell.CreateShortcut($Path)
	$shortcut.TargetPath = $BinaryPath
	$shortcut.WorkingDirectory = $InstallDir
	$shortcut.Description = 'Record, create and edit sound'
	$shortcut.Save()
}

function Uninstall-Resona([bool]$RemoveSettings) {
	$installDir = Join-Path $env:LOCALAPPDATA 'Programs\Resona'
	$startMenu = Join-Path ([Environment]::GetFolderPath('Programs')) 'Resona.lnk'
	$desktop = Join-Path ([Environment]::GetFolderPath('Desktop')) 'Resona.lnk'
	$key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Resona'

	Remove-Item $startMenu, $desktop -Force -ErrorAction SilentlyContinue
	Remove-Item $key -Recurse -Force -ErrorAction SilentlyContinue
	Remove-Item $installDir -Recurse -Force -ErrorAction SilentlyContinue

	if ($RemoveSettings) {
		Remove-Item (Join-Path $env:APPDATA 'Resona') -Recurse -Force -ErrorAction SilentlyContinue
		Write-Host 'Settings removed'
	}

	Write-Host 'Resona removed'
}

function Register-Uninstaller([string]$InstalledVersion) {
	$definition = "param([switch]`$Purge)`nfunction Uninstall-Resona {${function:Uninstall-Resona}}`nUninstall-Resona `$Purge.IsPresent`n"
	Set-Content -Path $UninstallScript -Value $definition -Encoding UTF8

	$command = "powershell.exe -NoProfile -ExecutionPolicy Bypass -File `"$UninstallScript`""

	New-Item -Path $UninstallKey -Force | Out-Null
	Set-ItemProperty -Path $UninstallKey -Name DisplayName -Value $AppName
	Set-ItemProperty -Path $UninstallKey -Name DisplayVersion -Value $InstalledVersion.TrimStart('v')
	Set-ItemProperty -Path $UninstallKey -Name Publisher -Value 'TheExeDEV'
	Set-ItemProperty -Path $UninstallKey -Name InstallLocation -Value $InstallDir
	Set-ItemProperty -Path $UninstallKey -Name DisplayIcon -Value $BinaryPath
	Set-ItemProperty -Path $UninstallKey -Name UninstallString -Value $command
	Set-ItemProperty -Path $UninstallKey -Name URLInfoAbout -Value "https://github.com/$Repository"
	Set-ItemProperty -Path $UninstallKey -Name NoModify -Value 1 -Type DWord
	Set-ItemProperty -Path $UninstallKey -Name NoRepair -Value 1 -Type DWord
}

function Install-Resona {
	$architecture = Get-Architecture
	$assetName = "resona-windows-$architecture.exe"
	$release = Get-Release
	$latest = $release.tag_name
	$current = Get-InstalledVersion

	if ($current -eq $latest) {
		Write-Host "$AppName $current is already installed"
		return
	}

	$asset = $release.assets | Where-Object { $_.name -eq $assetName } | Select-Object -First 1
	if (-not $asset) { throw "Release $latest has no build for windows-$architecture ($assetName)" }

	Assert-NotRunning
	Write-Host "Downloading $AppName $latest for windows-$architecture"

	New-Item -ItemType Directory -Path $InstallDir -Force | Out-Null
	$download = Join-Path $InstallDir "$BinaryName.download"

	Invoke-WebRequest -Uri $asset.url -Headers (Get-Headers 'application/octet-stream') -OutFile $download -UseBasicParsing
	if ((Get-Item $download).Length -eq 0) { throw 'Downloaded file is empty' }

	Move-Item -Path $download -Destination $BinaryPath -Force
	Set-Content -Path $VersionFile -Value $latest -Encoding ASCII

	New-Shortcut $StartMenuShortcut
	if ($Desktop) { New-Shortcut $DesktopShortcut }
	Register-Uninstaller $latest

	if ($current) {
		Write-Host "$AppName updated from $current to $latest"
	}
	else {
		Write-Host "$AppName $latest installed. Find it in the Start menu."
	}
}

function Update-Resona {
	if (-not (Get-InstalledVersion)) { throw "$AppName is not installed. Run with -Action install first." }
	Install-Resona
}

function Remove-Resona {
	if (-not (Test-Path $InstallDir)) { throw "$AppName is not installed" }
	Assert-NotRunning
	Uninstall-Resona $Purge.IsPresent
}

function Show-Status {
	$current = Get-InstalledVersion
	Write-Host "Platform:  windows-$(Get-Architecture)"
	Write-Host "Installed: $(if ($current) { $current } else { 'none' })"

	try {
		Write-Host "Latest:    $((Get-Release).tag_name)"
	}
	catch {
		Write-Host 'Latest:    unavailable'
	}
}

try {
	switch ($Action) {
		'install' { Install-Resona }
		'update' { Update-Resona }
		'uninstall' { Remove-Resona }
		'status' { Show-Status }
	}
}
catch {
	Write-Host "error: $($_.Exception.Message)" -ForegroundColor Red
	exit 1
}
