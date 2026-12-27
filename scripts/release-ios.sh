#!/usr/bin/env bash
# A release archive of the iOS app, and an .ipa for App Store distribution when this Mac can sign
# one (M17.4). Local only: the script never signs in, never uploads and changes no account.
#   scripts/release-ios.sh            build the core (scripts/build-mobile.sh ios), then archive
#   scripts/release-ios.sh --no-core  archive with the core already in mobile/ios/Generated
#   scripts/release-ios.sh --unsigned-ipa [--no-core]
#       the file for the GitHub release, ferris-idea-X.Y.Z-ios-unsigned.ipa and its .sha256, for
#       people who sign it themselves. The keychain and the profiles are not used to build it;
#       scripts/check-ios-unsigned-ipa.sh then reads them only to refuse their names.
# The version is the workspace's (Cargo.toml): MARKETING_VERSION is X.Y.Z, the build number
# X*1000000 + Y*1000 + Z, the same number as the Android versionCode.
# Signing: an "Apple Distribution" identity from the login keychain and an installed App Store
# provisioning profile for dev.ferrisidea.mobile that holds its certificate. Both are found at run
# time and stay in variables: no team, certificate name or profile is written to the repository
# or a log (the export options live in a private temp folder during the export only, and the
# xcodebuild log is redacted). Without them the archive is built unsigned, checked, and the script
# stops with exit code 3, saying what the owner has to provide.
# Output: mobile/ios/build/release (ignored by Git).
set -euo pipefail
cd "$(dirname "$0")/.."
. scripts/release-paths.sh

bundle_id=dev.ferrisidea.mobile
out=mobile/ios/build/release
archive="$out/FerrisIDEA.xcarchive"
log="$out/xcodebuild.log"

die() { echo "release-ios: $*" >&2; exit 1; }
unsigned="" core=yes
for arg; do
  case "$arg" in
    --unsigned-ipa) unsigned=yes ;;
    --no-core) core="" ;;
    *) die "unknown argument: $arg" ;;
  esac
done
for tool in xcodebuild xcodegen security plutil perl; do
  command -v "$tool" >/dev/null || die "$tool is missing"
done

version="$(sed -n 's/^version = "\([^"]*\)"$/\1/p' Cargo.toml | head -1)"
[[ "$version" =~ ^([0-9]+)\.([0-9]+)\.([0-9]+)$ ]] || die "no X.Y.Z version in Cargo.toml"
major=${BASH_REMATCH[1]} minor=$((10#${BASH_REMATCH[2]})) patch=$((10#${BASH_REMATCH[3]}))
((minor < 1000 && patch < 1000)) || die "minor and patch must stay below 1000 for the build number"
build=$((10#$major * 1000000 + minor * 1000 + patch))

# The signing identity: its SHA-1, name and team, read from the keychain into variables only.
identity_hash="" identity_name="" team=""
line=""
[ -n "$unsigned" ] || line="$(grep -m1 '"Apple Distribution: ' < <(security find-identity -v -p codesigning) || true)"
if [ -n "$line" ]; then
  identity_hash="$(awk '{print $2}' <<<"$line")"
  identity_name="${line#*\"}" identity_name="${identity_name%\"}"
  team="$(sed -n 's/.*(\([A-Z0-9]\{10\}\))$/\1/p' <<<"$identity_name")"
  [ -n "$team" ] || die "the distribution identity names no team"
fi

# An App Store profile (no device list) for the app, not expired, that holds the identity's certificate.
profile=""
find_profile() {
  local now dir f p i cert
  now="$(date -u +%Y-%m-%dT%H:%M:%SZ)"
  for dir in "$HOME/Library/Developer/Xcode/UserData/Provisioning Profiles" \
    "$HOME/Library/MobileDevice/Provisioning Profiles"; do
    for f in "$dir"/*.mobileprovision; do
      [ -f "$f" ] || continue
      p="$(security cms -D -i "$f" 2>/dev/null)" || continue
      field() { plutil -extract "$1" raw -o - - <<<"$p" 2>/dev/null; }
      [ "$(field Entitlements.application-identifier)" = "$team.$bundle_id" ] || continue
      field ProvisionedDevices >/dev/null && continue
      field ProvisionsAllDevices >/dev/null && continue
      [[ "$(field ExpirationDate)" > "$now" ]] || continue
      i=0
      while cert="$(field "DeveloperCertificates.$i")"; do
        if [ "$(base64 -D <<<"$cert" | shasum -a 1 | awk '{print toupper($1)}')" = "$identity_hash" ]; then
          profile="$(field UUID)"
          return 0
        fi
        i=$((i + 1))
      done
    done
  done
  return 0
}
[ -z "$team" ] || find_profile

# Everything xcodebuild prints goes through here: the identifiers never reach the log or the screen.
redact() {
  R_identity="$identity_name" R_hash="$identity_hash" R_profile="$profile" R_team="$team" perl -pe '
    for my $k (qw(identity hash profile team)) { my $v = $ENV{"R_$k"}; s/\Q$v\E/<$k>/g if length $v }'
}

# The archived app must carry what App Store Connect checks first.
check_app() {
  local app="$1" plist="$1/Info.plist"
  [ -d "$app" ] || die "no app in the archive"
  value() { plutil -extract "$1" raw -o - "$plist" 2>/dev/null || true; }
  [ "$(value CFBundleShortVersionString)" = "$version" ] || die "version is not $version"
  [ "$(value CFBundleVersion)" = "$build" ] || die "build number is not $build"
  [ -z "$(value ITSAppUsesNonExemptEncryption)" ] || die "the app answers the encryption question; that is the owner's to answer in App Store Connect"
  [ "$(value 'UISupportedInterfaceOrientations~ipad')" = 4 ] || die "the iPad orientations are missing"
  [ "$(value CFBundleIcons.CFBundlePrimaryIcon.CFBundleIconName)" = AppIcon ] || die "the app icon is missing"
  [ -f "$app/Assets.car" ] || die "the asset catalogue is missing"
  plutil -lint -s "$app/PrivacyInfo.xcprivacy" || die "the privacy manifest is missing or broken"
  [ "$(lipo -archs "$app/FerrisIDEA")" = arm64 ] || die "the binary is not arm64 only"
  # Neither a folder of the build machine nor the debug build's self-test belongs into a release.
  check_build_paths "$app" || die "the app did not pass the check for build paths (reason above)"
  ! grep -rqa SELFTEST "$app" || die "the app holds the debug build's self-test"
  echo "checked: $app (version $version, build $build, icon, privacy manifest, no encryption answer," \
    "orientations, arm64, no local paths, no self-test)"
}

if [ -n "$core" ]; then
  scripts/build-mobile.sh ios
fi
[ -d mobile/ios/Generated/FerrisIDEACore.xcframework ] || die "no core: run without --no-core"
(cd mobile/ios && xcodegen generate --quiet)
rm -rf "$out"
mkdir -p "$out"

signing=(CODE_SIGNING_ALLOWED=NO CODE_SIGN_IDENTITY= DEVELOPMENT_TEAM=)
[ -n "$profile" ] && signing=(CODE_SIGN_STYLE=Manual "CODE_SIGN_IDENTITY=$identity_hash"
  "DEVELOPMENT_TEAM=$team" "PROVISIONING_PROFILE_SPECIFIER=$profile")
echo "archiving version $version, build $build ($([ -n "$profile" ] && echo signed || echo unsigned))"
if ! xcodebuild archive -project mobile/ios/FerrisIDEA.xcodeproj -scheme FerrisIDEAMobile \
  -configuration Release -destination generic/platform=iOS -archivePath "$archive" \
  "MARKETING_VERSION=$version" "CURRENT_PROJECT_VERSION=$build" "${signing[@]}" 2>&1 | redact >"$log"; then
  tail -n 30 "$log" >&2
  die "archive failed, log: $log"
fi
app="$archive/Products/Applications/FerrisIDEA.app"
check_app "$app"

if [ -n "$unsigned" ]; then
  name="ferris-idea-$version-ios-unsigned.ipa"
  mkdir -p "$out/unsigned/Payload"
  cp -R "$app" "$out/unsigned/Payload/"
  # -X: no owner or group ids of this machine in the zip. -y: a link stays a link, for the check.
  (cd "$out/unsigned" && zip -qryX "../$name" Payload)
  (cd "$out" && shasum -a 256 "$name" >"$name.sha256")
  scripts/check-ios-unsigned-ipa.sh "$out/$name" "$version"
  echo "built UNSIGNED: $out/$name and $name.sha256"
  exit 0
fi

if [ -z "$identity_hash" ]; then
  echo "release-ios: no \"Apple Distribution\" identity in the keychain. The owner needs one (Xcode >" \
    "Settings > Accounts > Manage Certificates); the unsigned archive is in $archive." >&2
  exit 3
fi
if [ -z "$profile" ]; then
  echo "release-ios: no installed App Store provisioning profile for $bundle_id with the distribution" \
    "certificate. The owner creates the app record and the profile in the developer account and" \
    "downloads it; this script does not sign in. The unsigned archive is in $archive." >&2
  exit 3
fi
codesign --verify --strict --deep "$app" || die "the archive's signature does not verify"

# xcodebuild reads the options only from a file: a private temp folder, removed on exit.
export_options() {
  cat <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>method</key><string>app-store-connect</string>
  <key>destination</key><string>export</string>
  <key>signingStyle</key><string>manual</string>
  <key>signingCertificate</key><string>$identity_hash</string>
  <key>provisioningProfiles</key><dict><key>$bundle_id</key><string>$profile</string></dict>
  <key>manageAppVersionAndBuildNumber</key><false/>
  <key>uploadSymbols</key><true/>
</dict></plist>
EOF
}
tmp="$(mktemp -d "${TMPDIR:-/tmp}/ferris-idea-ipa.XXXXXX")"
chmod 700 "$tmp"
trap 'rm -rf "$tmp"' EXIT
export_options >"$tmp/options.plist"
if ! xcodebuild -exportArchive -archivePath "$archive" -exportPath "$out/export" \
  -exportOptionsPlist "$tmp/options.plist" 2>&1 | redact >>"$log"; then
  tail -n 30 "$log" >&2
  die "export failed, log: $log"
fi
ipa="$out/export/FerrisIDEA.ipa"
[ -f "$ipa" ] || die "no .ipa after the export"
check="$tmp/ipa"
unzip -q "$ipa" -d "$check"
check_app "$check/Payload/FerrisIDEA.app"
codesign --verify --strict --deep "$check/Payload/FerrisIDEA.app" || die "the .ipa's signature does not verify"
echo "built: $ipa"
echo "Not done here: App Store Connect's own validation and the upload (xcrun altool --validate-app," \
  "Transporter) need the owner's sign-in."
