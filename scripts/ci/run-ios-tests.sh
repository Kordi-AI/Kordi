#!/usr/bin/env bash
# Builds the Kordi Beta app and its tests unsigned, then runs one test plan of
# the Kordi Beta scheme on an iPhone simulator. The result bundle stays under
# .build for failure review.
#
# On a workstation only one run happens at a time across all checkouts: a run
# waits for a machine-wide lock, reuses one shared simulator, and shuts it down
# when it ends. On CI (GITHUB_ACTIONS) each run creates a simulator and deletes it.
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

on_ci=0
if [ -n "${GITHUB_ACTIONS:-}" ]; then on_ci=1; fi
derived_data="${KORDI_IOS_DERIVED_DATA:-.build/ios}"
result_bundle="${KORDI_IOS_RESULT_BUNDLE:-.build/ios-test-results/$plan.xcresult}"
lock_dir="${KORDI_IOS_TEST_LOCK_DIR:-$HOME/Library/Caches/kordi-ios-tests}/run.lock"
shared_name="${KORDI_IOS_SIMULATOR_NAME:-Kordi iOS Tests}"
app_bundle_id=ai.kordi.ios.beta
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
  if [ "$on_ci" -eq 1 ]; then
    echo "simulator: new $device_type, deleted after the run"
  else
    echo "lock: $lock_dir"
    echo "simulator: shared \"$shared_name\" ($device_type), shut down after the run"
  fi
  args="$(printf '%q ' "${xcodebuild_args[@]}")"
  destination="-destination 'platform=iOS Simulator,id=<simulator>'"
  echo "xcodebuild ${args}${destination} ONLY_ACTIVE_ARCH=YES build-for-testing"
  echo "xcodebuild ${args}${destination} -resultBundlePath $result_bundle test-without-building"
  exit 0
fi

udid=""
lock_held=0
cleanup() {
  local status=$?
  if [ -n "$udid" ]; then
    xcrun simctl shutdown "$udid" >/dev/null 2>&1 || true
    if [ "$on_ci" -eq 1 ]; then
      xcrun simctl delete "$udid" >/dev/null 2>&1 || true
    fi
  fi
  if [ "$lock_held" -eq 1 ]; then
    rm -rf "$lock_dir"
  fi
  exit "$status"
}
trap cleanup EXIT
trap 'exit 130' INT
trap 'exit 143' TERM HUP

if [ "$on_ci" -eq 0 ]; then
  mkdir -p "$(dirname "$lock_dir")"
  announced=0
  until mkdir "$lock_dir" 2>/dev/null; do
    holder="$(cat "$lock_dir/pid" 2>/dev/null || true)"
    # A lock whose process has ended, or that never recorded one, is left over.
    if { [ -n "$holder" ] && ! kill -0 "$holder" 2>/dev/null; } \
      || { [ -z "$holder" ] && [ -n "$(find "$lock_dir" -maxdepth 0 -mmin +1 2>/dev/null)" ]; }; then
      echo "• removing a lock left by an ended iOS test run${holder:+ (process $holder)}"
      rm -rf "$lock_dir"
      continue
    fi
    if [ "$announced" -eq 0 ]; then
      echo "• waiting for another iOS test run${holder:+ (process $holder)} to finish"
      announced=1
    fi
    sleep 5
  done
  lock_held=1
  echo "$$" > "$lock_dir/pid"
fi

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

if [ "$on_ci" -eq 1 ]; then
  udid="$(xcrun simctl create "Kordi $plan $$" "$device_type" "$runtime")"
else
  udid="$(xcrun simctl list devices --json | NAME="$shared_name" DEVICE_TYPE="$device_type" RUNTIME="$runtime" node -e '
    let input = "";
    process.stdin.on("data", (chunk) => { input += chunk; });
    process.stdin.on("end", () => {
      const devices = JSON.parse(input).devices[process.env.RUNTIME] ?? [];
      const shared = devices.find((device) => device.isAvailable
        && device.name === process.env.NAME && device.deviceTypeIdentifier === process.env.DEVICE_TYPE);
      if (shared) process.stdout.write(shared.udid);
    });
  ')"
  if [ -z "$udid" ]; then
    echo "• create the shared simulator \"$shared_name\""
    udid="$(xcrun simctl create "$shared_name" "$device_type" "$runtime")"
  fi
fi
# Build for this simulator only, so only its architecture compiles. Boot it
# afterwards: booting during the build slows the build on small runners.
echo "• build the app and the $plan tests for $device_type ($runtime)"
xcodebuild "${xcodebuild_args[@]}" -destination "platform=iOS Simulator,id=$udid" ONLY_ACTIVE_ARCH=YES build-for-testing

echo "• boot the simulator"
xcrun simctl bootstatus "$udid" -b >/dev/null
if [ "$on_ci" -eq 0 ]; then
  # The shared simulator starts each run without the previous run's app data.
  xcrun simctl uninstall "$udid" "$app_bundle_id" >/dev/null 2>&1 || true
fi

echo "• run $plan"
rm -rf "$result_bundle"
mkdir -p "$(dirname "$result_bundle")"
xcodebuild "${xcodebuild_args[@]}" \
  -destination "platform=iOS Simulator,id=$udid" \
  -resultBundlePath "$result_bundle" \
  test-without-building
