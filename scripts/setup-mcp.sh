#!/bin/sh
# Provision the project viewer in the same private home as XR Mix.command.
set -eu
cd "$(dirname "$0")/.."
umask 077

headers=.local/mcp-headers.json
if [ "$#" -eq 0 ]; then
  if [ -e "$headers" ]; then
    echo 'Project viewer already configured. Use --rotate to replace its token.'
    exit 0
  fi
elif [ "$#" -ne 1 ] || [ "$1" != --rotate ]; then
  echo "Usage: $0 [--rotate]" >&2
  exit 2
fi

mkdir -p .local
tmp=$(mktemp .local/mcp-headers.XXXXXXXX)
trap 'rm -f "$tmp"' EXIT
token=$(./target/release/xr-mix --home .local agent project-viewer --read-only)
printf '{"Authorization":"Bearer %s"}\n' "$token" > "$tmp"
mv "$tmp" "$headers"
echo 'Configured project-viewer for XR Mix. Open a new project session with the console running.'
