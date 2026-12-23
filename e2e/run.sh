#!/bin/bash
set -eu
cd "$(dirname "$0")/.."
profile=$(mktemp -d)
echo "Temporary test profile $profile"
mkdir -m 700 "$profile/run"
export WEBDRIVER_URL=http://127.0.0.1:4497
unset XDG_CONFIG_HOME XDG_DATA_HOME XDG_CACHE_HOME XDG_STATE_HOME WAYLAND_DISPLAY
export HOME="$profile" XDG_RUNTIME_DIR="$profile/run" WEBKIT_DISABLE_COMPOSITING_MODE=1 GDK_BACKEND=x11
# Offline: every search source goes through a proxy that is not there, so the run is repeatable.
export HTTPS_PROXY=http://127.0.0.1:9
export APP="${SIMPLE_ID_TEST_BINARY:-${CARGO_TARGET_DIR:-$PWD/target}/debug/simple-id}"
xvfb-run -a -s "-screen 0 1400x900x24" dbus-run-session -- bash -eu -c '
 tauri-driver --port 4497 &
 driver=$!
 trap "kill $driver || true" EXIT
 sleep 2
 if command -v import >/dev/null; then export E2E_X11_SHOTS="$DISPLAY"; fi
 python3 -B e2e/test.py
'
