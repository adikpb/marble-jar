#!/usr/bin/env bash
# Single-source release version check.
#
# Reads Cargo.toml and AndroidManifest.xml and verifies that they agree:
#   Cargo.toml package.version == AndroidManifest android:versionName
#   AndroidManifest android:versionCode is a positive integer
#
# Usage:
#   scripts/version.sh                 print the release version (e.g. 1.4.0)
#   scripts/version.sh --build-number  print the Android versionCode / iOS CFBundleVersion
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

read -r cargo_version manifest_version manifest_code <<<"$(python3 - "$root/Cargo.toml" "$root/AndroidManifest.xml" <<'PY'
import sys, tomllib, xml.etree.ElementTree as ET

cargo = tomllib.load(open(sys.argv[1], "rb"))
package = cargo.get("package", {})
version = package.get("version", "") if isinstance(package, dict) else ""

root = ET.parse(sys.argv[2]).getroot()
android = "{http://schemas.android.com/apk/res/android}"
manifest_version = root.attrib.get(android + "versionName", "")
manifest_code = root.attrib.get(android + "versionCode", "")
print(version, manifest_version, manifest_code)
PY
)"

die() {
  echo "version.sh: $*" >&2
  exit 1
}

[ -n "$cargo_version" ] || die "missing package.version in Cargo.toml"
[ "$manifest_version" = "$cargo_version" ] || die "Cargo.toml version '$cargo_version' does not match AndroidManifest.xml versionName '$manifest_version'"
case "$manifest_code" in
  ''|*[!0-9]*) die "AndroidManifest.xml android:versionCode must be a positive integer, got '$manifest_code'" ;;
esac
[ "$manifest_code" -gt 0 ] || die "AndroidManifest.xml android:versionCode must be greater than zero"

case "${1:-}" in
  '') printf '%s\n' "$cargo_version" ;;
  --build-number) printf '%s\n' "$manifest_code" ;;
  *) die "unknown argument: $1" ;;
esac
