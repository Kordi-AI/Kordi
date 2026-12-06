#!/usr/bin/env bash
# Builds the Kordi Beta app and its tests unsigned, then runs one test plan of
# the Kordi Beta scheme on a simulator created for this run. The simulator is
# deleted on exit; the result bundle stays under .build for failure review.
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$repo_root"

plan=KordiUnit
print_plan=0
while [ "$#" -gt 0 ]; do
  case "$1" in
    --plan)
      plan="${2:?run-ios-tests: --plan needs a test plan name}"
      shift 2
      ;;
    --print-plan)
      print_plan=1
      shift
      ;;
    *)
      echo "run-ios-tests: unknown argument: $1" >&2
      exit 1
      ;;
  esac
done

derived_data="${KORDI_IOS_DERIVED_DATA:-.build/ios}"
result_bundle="${KORDI_IOS_RESULT_BUNDLE:-.build/ios-test-results/$plan.xcresult}"
# Layout and pixel checks in KordiTests are calibrated on this device.
device_type="${KORDI_IOS_SIMULATOR_DEVICE_TYPE:-com.apple.CoreSimulator.SimDeviceType.iPhone-17-Pro}"
xcodebuild_args=(
  -project app/ios/Kordi.xcodeproj
  -scheme 'Kordi Beta'
  -configuration Beta
  -testPlan "$plan"
  -derivedDataPath "$derived_data"
  CODE_SIGNING_ALLOWED=NO
  CODE_SIGNING_REQUIRED=NO
)

if [ "$print_plan" -eq 1 ]; then
  args="$(printf '%q ' "${xcodebuild_args[@]}")"
  echo "xcodebuild ${args}-destination 'generic/platform=iOS Simulator' build-for-testing"
  echo "xcodebuild ${args}-destination 'platform=iOS Simulator,id=<new $device_type>' -resultBundlePath $result_bundle test-without-building"
  exit 0
fi

echo "• build the app and the $plan tests"
xcodebuild "${xcodebuild_args[@]}" -destination 'generic/platform=iOS Simulator' build-for-testing

runtime="${KORDI_IOS_SIMULATOR_RUNTIME:-}"
if [ -z "$runtime" ]; then
  runtime="$(xcrun simctl list runtimes --json | DEVICE_TYPE="$device_type" node -e '
    let input = "";
    process.stdin.on("data", (chunk) => { input += chunk; });
    process.stdin.on("end", () => {
      const [newest] = JSON.parse(input).runtimes
        .filter((runtime) => runtime.platform === "iOS" && runtime.isAvailable)
        .filter((runtime) => runtime.supportedDeviceTypes.some((type) => type.identifier === process.env.DEVICE_TYPE))
        .sort((a, b) => b.version.localeCompare(a.version, undefined, { numeric: true }));
      if (newest) process.stdout.write(newest.identifier);
    });
  ')"
fi
if [ -z "$runtime" ]; then
  echo "run-ios-tests: no available iOS runtime supports $device_type" >&2
  xcrun simctl list runtimes >&2 || true
  exit 1
fi

udid="$(xcrun simctl create "Kordi $plan $$" "$device_type" "$runtime")"
cleanup() {
  xcrun simctl shutdown "$udid" >/dev/null 2>&1 || true
  xcrun simctl delete "$udid" >/dev/null 2>&1 || true
}
trap cleanup EXIT

echo "• run $plan on $device_type ($runtime)"
rm -rf "$result_bundle"
mkdir -p "$(dirname "$result_bundle")"
xcodebuild "${xcodebuild_args[@]}" \
  -destination "platform=iOS Simulator,id=$udid" \
  -resultBundlePath "$result_bundle" \
  test-without-building
