#!/usr/bin/env bash
set -euo pipefail

# Read-only native startup smoke test. It verifies that Bluet launches, stays
# alive, renders through the real GPUI window, and leaves BlueZ state unchanged.
project="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
binary="${BLUET_BINARY:-$project/target/release/bluet}"
capture=0
wayland=0
case "${1:-}" in
  "") ;;
  --capture) capture=1 ;;
  --wayland) wayland=1 ;;
  *) echo "Usage: $0 [--capture|--wayland]" >&2; exit 2 ;;
esac
if (( wayland )); then
  if [[ -z "${WAYLAND_DISPLAY:-}" || -z "${XDG_RUNTIME_DIR:-}" ]]; then
    echo "--wayland needs a real Wayland compositor session." >&2
    exit 1
  fi
fi

if [[ ! -x "$binary" ]]; then
  echo "Build Bluet first: cargo build --release" >&2
  exit 1
fi
if ! command -v busctl >/dev/null; then
  echo "busctl is required to compare BlueZ state" >&2
  exit 1
fi

snapshot_bluez() {
  busctl --system --json=short call org.bluez / \
    org.freedesktop.DBus.ObjectManager GetManagedObjects |
    python3 -c '
import json, sys
data = json.load(sys.stdin)["data"][0]
keys = ("Powered", "Discoverable", "Discovering", "Pairable",
        "Connected", "Paired", "Trusted")
state = {}
for path, interfaces in sorted(data.items()):
    for iface in ("org.bluez.Adapter1", "org.bluez.Device1"):
        props = interfaces.get(iface)
        if props:
            state[path + " " + iface] = {
                key: props[key]["data"] for key in keys if key in props
            }
print(json.dumps(state, sort_keys=True))
'
}

before="$(snapshot_bluez)"
log="$(mktemp "${TMPDIR:-/tmp}/bluet-smoke-XXXXXX.log")"
if (( wayland )); then
  # Prevent a successful X11 fallback from being mistaken for Wayland.
  env -u DISPLAY WAYLAND_DEBUG=client "$binary" >"$log" 2>&1 &
else
  "$binary" >"$log" 2>&1 &
fi
pid=$!
trap 'kill "$pid" 2>/dev/null || true; wait "$pid" 2>/dev/null || true' EXIT
if (( wayland )); then
  # A process remaining alive is not enough. Verify that the compositor
  # configured its xdg window and GPUI submitted an actual Wayland buffer.
  for _ in $(seq 1 120); do
    if grep -Eq 'xdg_toplevel[@#][0-9]+\.configure\(' "$log" &&
      grep -Eq 'wl_surface[@#][0-9]+\.attach\(wl_buffer[@#][0-9]+' "$log"; then
      break
    fi
    kill -0 "$pid" 2>/dev/null || break
    sleep 0.25
  done
  if ! grep -Eq 'xdg_toplevel[@#][0-9]+\.configure\(' "$log" ||
    ! grep -Eq 'wl_surface[@#][0-9]+\.attach\(wl_buffer[@#][0-9]+' "$log"; then
    echo "Did not observe Wayland window configuration and a rendered buffer:" >&2
    tail -n 80 "$log" >&2
    exit 1
  fi
else
  sleep 4
fi

if ! kill -0 "$pid" 2>/dev/null; then
  echo "Bluet exited during startup:" >&2
  cat "$log" >&2
  exit 1
fi

if (( capture )) && [[ -n "${HYPRLAND_INSTANCE_SIGNATURE:-}" ]] && command -v hyprctl >/dev/null; then
  address="$(hyprctl clients -j | python3 -c '
import json, sys
pid = int(sys.argv[1])
for client in json.load(sys.stdin):
    if client.get("pid") == pid:
        print(client["address"])
        break
' "$pid")"
  if [[ -n "$address" ]]; then
    workspace="$(hyprctl clients -j | python3 -c '
import json, sys
pid = int(sys.argv[1])
for client in json.load(sys.stdin):
    if client.get("pid") == pid:
        print(client["workspace"]["id"])
        break
' "$pid")"
    if [[ -n "$workspace" ]]; then
      hyprctl eval "hl.dispatch(hl.dsp.focus({workspace=\"$workspace\"}))" >/dev/null
      sleep 0.3
    fi
    hyprctl eval "hl.dispatch(hl.dsp.focus({window=\"address:$address\"}))" >/dev/null
    sleep 0.3
    hyprctl eval 'hl.dispatch(hl.dsp.window.float({action="set"})); hl.dispatch(hl.dsp.window.resize({exact=true,x=1440,y=1000})); hl.dispatch(hl.dsp.window.center()); hl.dispatch(hl.dsp.window.bring_to_top())' >/dev/null
    sleep 1
    if [[ "$capture" == 1 ]] && command -v grim >/dev/null; then
      mkdir -p "$project/artifacts"
      geometry="$(hyprctl clients -j | python3 -c '
import json, sys
pid = int(sys.argv[1])
for client in json.load(sys.stdin):
    if client.get("pid") == pid:
        x, y = client["at"]
        w, h = client["size"]
        print(f"{x},{y} {w}x{h}")
        break
' "$pid")"
      if [[ -n "$geometry" ]]; then
        # Never overwrite the committed reference frame: write the candidate
        # next to it so parity-check.py can compare the two.
        capture_path="$project/artifacts/bluet-native.live.png"
        grim -g "$geometry" "$capture_path"
        echo "Captured $capture_path"
        echo "Compare with: ./scripts/parity-check.py $capture_path"
      fi
    fi
  fi
fi

sleep 1
if ! kill -0 "$pid" 2>/dev/null; then
  echo "Bluet exited while rendering:" >&2
  cat "$log" >&2
  exit 1
fi
if grep -qiE 'panic|ERROR' "$log"; then
  echo "Bluet logged an error:" >&2
  cat "$log" >&2
  kill "$pid" 2>/dev/null || true
  exit 1
fi

kill "$pid" 2>/dev/null || true
for _ in $(seq 1 50); do
  kill -0 "$pid" 2>/dev/null || break
  sleep 0.1
done
kill -9 "$pid" 2>/dev/null || true
wait "$pid" 2>/dev/null || true
trap - EXIT

after="$(snapshot_bluez)"
if [[ "$before" != "$after" ]]; then
  echo "Bluet startup changed BlueZ state:" >&2
  diff <(echo "$before") <(echo "$after") >&2 || true
  exit 1
fi

if (( wayland )); then
  echo "PASS compositor configured the native Wayland window and Bluet submitted a buffer."
fi
echo "PASS native startup leaves the service's adapter/device state unchanged."
rm -f "$log"
