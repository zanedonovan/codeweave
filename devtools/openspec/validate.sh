#!/bin/sh
# Developer tool only. No global installation, provider sign-in or changes to agent settings.
set -eu
project=$(CDPATH= cd -- "$(dirname -- "$0")/../.." && pwd -P)
tmp=$(mktemp -d)
trap 'rm -rf -- "$tmp"' EXIT
mkdir -p "$tmp/home" "$tmp/tool"
export HOME="$tmp/home" XDG_CONFIG_HOME="$tmp/home/config" XDG_DATA_HOME="$tmp/home/data"
export OPENSPEC_TELEMETRY=0 DO_NOT_TRACK=1 CI=1
export npm_config_userconfig=/dev/null npm_config_update_notifier=false
export npm_config_cache="${CODEWEAVE_OPENSPEC_CACHE:-$project/devtools/openspec/.cache}"
cp "$project/devtools/openspec/package.json" "$project/devtools/openspec/package-lock.json" "$tmp/tool/"
npm ci --prefix "$tmp/tool" --ignore-scripts --no-audit --no-fund
cd "$project"
test "$("$tmp/tool/node_modules/.bin/openspec" --version)" = "2.4.2"
exec_validate="$tmp/tool/node_modules/.bin/openspec"
"$exec_validate" validate --all --strict
