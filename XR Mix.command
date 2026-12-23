#!/bin/zsh
set -eu
cd "$(dirname "$0")"
bin=./target/release/xr-mix
url=http://127.0.0.1:8787/
export XR_MIX_HOME="${XR_MIX_HOME:-.local}"
if [[ ! -x "$bin" ]]; then
  echo 'Build XR Mix first. Run these commands in the xr-mix folder.'
  echo '  (cd web && bun install --frozen-lockfile && bun run build)'
  echo '  cargo build --locked --release'
  exit 1
fi
if curl --silent --max-time 2 --noproxy '*' "$url" | grep -q '<title>XR Mix</title>'; then
  echo 'XR Mix is already running. Use this code within five minutes for a new browser.'
  "$bin" pair
  open "$url"
  echo 'Press Return to close this launcher. The server will stay running.'
  read -r
else
  if [[ -f "$XR_MIX_HOME/profile.json" && -z "${XR_PROFILE:-}" ]]; then
    export XR_PROFILE="$XR_MIX_HOME/profile.json"
  fi
  exec "$bin" serve --open
fi
