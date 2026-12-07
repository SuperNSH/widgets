#!/bin/bash
set -euo pipefail
export LC_ALL=C
ROOT=$(cd "$(dirname "$0")/.." && pwd)
A=$ROOT/android
SDK=${ANDROID_HOME:-${ANDROID_SDK_ROOT:-$HOME/Library/Android/sdk}}
PLATFORM=${NSH_WIDGETS_ANDROID_PLATFORM:-$(ls -d "$SDK"/platforms/android-* | sort -V | tail -1)}
WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT
mkdir -p "$WORK/classes" "$WORK/aar"
javac --release 11 -nowarn -cp "$PLATFORM/android.jar" -d "$WORK/classes" $(find "$A/src" -name '*.java')
(cd "$WORK/classes" && jar cf "$WORK/aar/classes.jar" .)
cp "$A/AndroidManifest.xml" "$WORK/aar/"
cp -R "$A/res" "$WORK/aar/res"
{
  n=0
  while IFS= read -r f; do
    printf 'int drawable %s 0x7f05%04x\n' "$(basename "$f" .xml)" $n
    n=$((n+1))
  done < <(find "$A/res/drawable" -maxdepth 1 -name '*.xml' -print | LC_ALL=C sort)
  n=0
  while IFS= read -r id; do
    printf 'int id %s 0x7f01%04x\n' "$id" $n
    n=$((n+1))
  done < <(grep -ho '@+id/[a-z_]*' "$A"/res/layout/*.xml | sed 's#@+id/##' | LC_ALL=C sort -u)
  n=0
  while IFS= read -r f; do
    printf 'int layout %s 0x7f02%04x\n' "$(basename "$f" .xml)" $n
    n=$((n+1))
  done < <(find "$A/res/layout" -maxdepth 1 -name '*.xml' -print | LC_ALL=C sort)
} > "$WORK/aar/R.txt"
rm -f "$A/nsh-widgets.aar"
(cd "$WORK/aar" && find . -exec touch -t 202601010000 {} + && zip -qrX "$A/nsh-widgets.aar" AndroidManifest.xml R.txt classes.jar res)
"$ROOT/scripts/aar-sources.sh" > "$A/nsh-widgets.aar.sources"
echo "built $A/nsh-widgets.aar ($(wc -l < "$WORK/aar/R.txt" | tr -d ' ') resources)"
