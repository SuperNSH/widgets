#!/usr/bin/env bash
set -euo pipefail
cli=$(realpath "$1")
work=$(mktemp -d)
export HOME="$work/home"
unset XDG_DATA_HOME XDG_CONFIG_HOME WAYLAND_DISPLAY
store="$work/store"
kind="$store/nsh/widgets/Board"
mkdir -p "$kind" "$HOME/.config" "$HOME/.local/share/applications"

cat > "$kind/snapshot.json" <<'JSON'
{"v":1,"url":"nshtest://opened","root":{"t":"col","children":[
  {"t":"button","text":"+1","action":"inc:count","style":{"pad":[40,100,40,100],"bg":["#2563eb","#60a5fa"]}},
  {"t":"text","text":"Count {count}","style":{"pad":[60,0,60,0]}}
]}}
JSON
echo '{"schema":1,"data":{"count":1}}' > "$kind/data.json"

printf '#!/bin/sh\nprintf %%s "$1" > %s/opened\n' "$work" > "$work/open.sh"
chmod +x "$work/open.sh"
printf '[Desktop Entry]\nType=Application\nName=nshtest\nExec=%s/open.sh %%u\nMimeType=x-scheme-handler/nshtest;\n' "$work" \
  > "$HOME/.local/share/applications/nshtest.desktop"
printf '[Default Applications]\nx-scheme-handler/nshtest=nshtest.desktop\n' > "$HOME/.config/mimeapps.list"

"$cli" window Board --dir "$store" --anchor top-left --margin 0,0 --command "$cli" --out "$work/window"
gjs "$work/window/window.js" &
window_pid=$!
trap 'kill "$window_pid" 2>/dev/null || true' EXIT

wait_for() {
  for _ in $(seq 100); do
    if "$@" >/dev/null 2>&1; then return 0; fi
    sleep 0.2
  done
  echo "timed out: $*" >&2
  return 1
}

wait_for xdotool search --name "nsh-widgets Board"
id=$(xdotool search --name "nsh-widgets Board" | head -n 1)
sleep 5
eval "$(xdotool getwindowgeometry --shell "$id")"
echo "window: ${WIDTH}x${HEIGHT}"

xdotool mousemove --window "$id" 100 50 click 1
wait_for grep -q '"count":2' "$kind/data.json"
echo "ok: a press on the button counts"
sleep 1
if [ -e "$work/opened" ]; then
  echo "a press on a button also opened the widget's url" >&2
  exit 1
fi
echo "ok: a press on a button does not open the url"

xdotool mousemove --window "$id" 100 $((HEIGHT - 30)) click 1
wait_for test -s "$work/opened"
grep -qx 'nshtest://opened' "$work/opened"
echo "ok: a press on the card opens the widget's url"
