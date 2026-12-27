# Builds the standalone Windows archive of Ferris IDEA (ADR-0036 decision 6): release build for
# x86_64-pc-windows-msvc, a ZIP that runs unpacked from any folder, its checks and a SHA-256 list.
# First run 2026-12-25, in a Windows 11 virtual machine on Arm that translates x64. No Windows build is
# published before its window has opened and the owner-only access lists have been tested (rule 3.9):
# the Release workflow does both for every build.
# It signs nothing, so every file name carries -unsigned (rule 3.9), and it uploads nothing.
#
#   release-windows.ps1 -Out DIR [-SkipStartTest]
#
# Needs Windows with the MSVC build tools and the Windows SDK (fxc.exe compiles the window's
# shaders). The start test opens the window on the desktop of the session and closes it again.
param(
  [Parameter(Mandatory = $true)][string]$Out,
  [switch]$SkipStartTest
)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version 3.0
Set-Location (Join-Path $PSScriptRoot '..')
$env:FERRIS_IDEA_NO_TAKEOVER = '1'

function Fail([string]$why) { Write-Host "error: $why"; exit 1 }
# Runs a program and ends the script when it fails.
function Run([string]$program, [string[]]$arguments) {
  & $program @arguments
  if ($LASTEXITCODE -ne 0) { Fail "$program failed with exit code $LASTEXITCODE" }
}

$triple = 'x86_64-pc-windows-msvc'
$version = ([regex]'(?m)^\[workspace\.package\][^\[]*?^version = "([^"]+)"').Match(
  (Get-Content -Raw Cargo.toml)).Groups[1].Value
if (-not $version) { Fail 'no version in Cargo.toml' }
if (git status --porcelain --untracked-files=no) { Fail 'the working tree has changes' }
$commit = (git rev-parse HEAD).Trim()
$time = [DateTimeOffset]::FromUnixTimeSeconds([long](git show -s --format=%ct HEAD)).UtcDateTime
Write-Host "commit $commit, version $version, unsigned"

# The C and C++ runtime is linked in, so the program needs no installed redistributable; no path of
# the build machine stays in it.
$src = (Get-Location).Path
$cargoHome = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $env:USERPROFILE '.cargo' }
$flags = @(
  '-Ctarget-feature=+crt-static',
  "--remap-path-prefix=$src=/build/ferris-idea",
  "--remap-path-prefix=$cargoHome=/build/cargo"
)
$env:CARGO_ENCODED_RUSTFLAGS = $flags -join [char]0x1f
# C through clang-cl: tree-sitter-scss passes -Wno-unused-parameter, which cl.exe refuses (D8021, seen on
# Windows on 2026-11-25). C++ stays with cl.exe.
if (-not $env:CC_x86_64_pc_windows_msvc) {
  if (-not (Get-Command clang-cl -ErrorAction SilentlyContinue)) {
    Fail 'clang-cl is not on the PATH (part of LLVM, or of the Visual Studio Build Tools as an option)'
  }
  $env:CC_x86_64_pc_windows_msvc = 'clang-cl'
}
Run cargo @('build', '--release', '--locked', '-p', 'ferris-idea', '--target', $triple)
$target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { 'target' }
$exe = Join-Path $target "$triple/release/ferris-idea.exe"

$said = (& $exe --version | Out-String).Trim()
if ($LASTEXITCODE -ne 0) { Fail 'ferris-idea --version does not run' }
if (-not $said.StartsWith("ferris-idea $version ")) { Fail "ferris-idea --version says '$said'" }
if ($said -notmatch 'unsigned') { Fail "ferris-idea --version does not say that it is unsigned: '$said'" }

New-Item -ItemType Directory -Force $Out | Out-Null
$Out = (Resolve-Path $Out).Path
$folder = "ferris-idea-$version-windows-x86_64"
$work = Join-Path $Out 'work-windows'
if (Test-Path $work) { Remove-Item -Recurse -Force $work }
$inside = New-Item -ItemType Directory (Join-Path $work $folder)
Copy-Item $exe, LICENSE.md, NOTICE, THIRD-PARTY-NOTICES.md $inside
Copy-Item -Recurse LICENSES $inside
Get-ChildItem -Recurse $inside | ForEach-Object { $_.LastWriteTimeUtc = $time }

$zip = Join-Path $Out "$folder-unsigned.zip"
if (Test-Path $zip) { Remove-Item $zip }
Add-Type -AssemblyName System.IO.Compression.FileSystem
[IO.Compression.ZipFile]::CreateFromDirectory(
  (Join-Path $work $folder), $zip, [IO.Compression.CompressionLevel]::Optimal, $true)

# What is checked is the archive, unpacked in a folder of its own.
$check = Join-Path $work 'check'
[IO.Compression.ZipFile]::ExtractToDirectory($zip, $check)
$unpacked = Join-Path $check "$folder/ferris-idea.exe"
if ((& $unpacked --version | Out-String).Trim() -ne $said) { Fail 'the unpacked program does not run' }
if ($SkipStartTest) {
  Write-Host 'start test skipped: nothing here says that the window opens'
} else {
  & (Join-Path $PSScriptRoot 'windows-start-test.ps1') -Exe $unpacked -Out $Out
  if ($LASTEXITCODE -ne 0) { Fail 'the window start test failed' }
}

$sum = (Get-FileHash -Algorithm SHA256 $zip).Hash.ToLowerInvariant()
[IO.File]::WriteAllText(
  (Join-Path $Out "$folder-unsigned.sha256"), "$sum  $(Split-Path -Leaf $zip)`n")
Remove-Item -Recurse -Force $work
Write-Host "$sum  $(Split-Path -Leaf $zip)"
exit 0
