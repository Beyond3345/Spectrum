"""Turns the dump of 2.8.1's composer data into spectrum-diagram's assets.

Run from spectrum-native/, after the dump (needs the 2.8 app's node_modules; see build.mjs):

    cd tools/composer_dump && node build.mjs && node out.mjs "$PWD/data" "$PWD/../../../apps/frontend/src/diagram"
    cd ../.. && python3 tools/composer_dump/assets.py tools/composer_dump/data

2.8.1's code is frozen, so this only runs again if the dump script changes.
"""

import json
import os
import re
import sys

src = sys.argv[1]
catalogue = json.load(open(f"{src}/catalogue.json"))
thumbs = {k: re.sub(r"^<svg[^>]*>|</svg>$", "", v) for k, v in json.load(open(f"{src}/thumbs.json")).items()}
starters = {s["id"]: json.load(open(f"{src}/starters/{s['id']}.json"))["text"] for s in catalogue["starters"]}
compat = json.load(open(f"{src}/compat.json"))


def write(path, data, indent=None):
    with open(path, "w") as out:
        json.dump(data, out, ensure_ascii=False, indent=indent, separators=(",", ":"))
        out.write("\n")
    print(path, os.path.getsize(path))


os.makedirs("assets/diagram", exist_ok=True)
write("assets/diagram/catalogue.json", catalogue)
write("assets/diagram/thumbs.json", thumbs, 0)
write("assets/diagram/starters.json", starters, 0)
write("crates/spectrum-diagram/tests/fixtures/compat.json", compat, 0)
# session 9c: the circuit catalogue, the symbol sets' TeX and 2.8's code for the Circuits studio's tests
write("assets/diagram/circuit.json", json.load(open(f"{src}/circuit.json")))
write("crates/spectrum-diagram/tests/fixtures/circuits.json", json.load(open(f"{src}/circuits-fixture.json")))
