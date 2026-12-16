#!/usr/bin/env bash
set -euo pipefail
binary=$(realpath "$1")
log=$(realpath -m "$2")
export LIBGL_ALWAYS_SOFTWARE=1 WGPU_BACKEND=vulkan
export WINIT_UNIX_BACKEND=x11
unset WAYLAND_DISPLAY
xvfb-run -a -s '-screen 0 1280x800x24 -nolisten tcp' bash -c '
  set -euo pipefail
  "$1" >"$2" 2>&1 & pid=$!
  trap "kill -TERM $pid 2>/dev/null || :; wait $pid 2>/dev/null || :" EXIT
  for ((i=0; i<125; i++)); do
    kill -0 "$pid"
    if xdotool search --onlyvisible --pid "$pid" --name "^Cafeteria Food Fight$" >/dev/null 2>&1; then
      sleep 2
      kill -0 "$pid"
      if grep -Eiq "panicked|failed to load asset|failed to initialize renderer|failed to find.*adapter" "$2"; then
        cat "$2" >&2
        exit 1
      fi
      exit 0
    fi
    sleep .20
  done
  echo "Game did not open a visible native window" >&2
  cat "$2" >&2
  exit 1
' smoke "$binary" "$log" || { cat "$log" >&2; exit 1; }
echo "Native entry point opened and held a visible window"
