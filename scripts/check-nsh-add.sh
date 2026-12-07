#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."

version=$(cargo metadata --no-deps --format-version 1 | jq -er '.packages[] | select(.name == "nsh-widgets") | .version')
package=$PWD/target/package/nsh-widgets-$version
if [ ! -d "$package" ]; then
  [ -f "$package.crate" ] || { echo "missing $package.crate; run scripts/publish-crates.sh verify first" >&2; exit 1; }
  tar xzf "$package.crate" -C target/package
fi

app=$(mktemp -d)
trap 'rm -rf "$app"' EXIT
cd "$app"
echo '{ "name": "consumer", "id": "dev.supernsh.consumer", "entry": "App.tsx" }' > nsh.json
cat > App.tsx <<'TSX'
import { mount, Text } from "nsh";
import { Widgets } from "nsh-widgets";
import { snapshot } from "nsh-widgets/base";
import { Card, Header } from "nsh-widgets/kit";

const tree = Card(Header("consumer"));
const label = `${typeof Widgets.setUi}:${typeof snapshot}:${tree.t}`;

mount(() => <Text>{label}</Text>);
TSX
nsh init .
nsh add --path "$package"
nsh check
grep -q 'setUi(kind: string, json: string): string;' .nsh/types/nsh-widgets/native.d.ts
grep -q 'nextChange(kind: string): Promise<string>;' .nsh/types/nsh-widgets/native.d.ts
nsh build
sed -i.bak 's/Widgets/Widgetsx/g' App.tsx
if nsh check > check.log 2>&1; then echo "nsh check accepted a misspelled import" >&2; exit 1; fi
grep -q "Widgetsx" check.log
