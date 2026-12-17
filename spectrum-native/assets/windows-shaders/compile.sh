#!/bin/sh
# Compiles GPUI's Windows shaders into assets/windows-shaders/<version> on a Mac, once per GPUI version: Microsoft's
# own fxc.exe, from the Windows SDK installer, under Wine in a throwaway container. Same flags as
# gpui_renderer_d3d11's build.rs. `cargo xtask package-windows` uses them when it runs on a Mac.
# Needs: Docker, python3, brew install msitools. Downloading accepts the Windows SDK licence.
set -eu
cd "$(dirname "$0")/../.."
src=$(cargo metadata --format-version 1 --filter-platform x86_64-pc-windows-msvc | python3 -c '
import json,os,sys
print([os.path.dirname(p["manifest_path"]) for p in json.load(sys.stdin)["packages"] if p["name"]=="gpui_renderer_d3d11"][0])')
out=assets/windows-shaders/$(basename "$src" | sed 's/^gpui_renderer_d3d11-//')
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
python3 - "$tmp" <<'PY'
import hashlib, json, re, sys, urllib.request
get = lambda u: urllib.request.urlopen(u).read()
channel = json.loads(get("https://aka.ms/vs/17/release/channel"))
url = next(i for i in channel["channelItems"] if i["id"].endswith("Manifests.VisualStudio"))["payloads"][0]["url"]
sdk = next(p for p in json.loads(get(url))["packages"] if p["id"] == "Win11SDK_10.0.22621")
files = {f["fileName"].split("\\")[-1]: f for f in sdk["payloads"]}
def save(name):
    data = get(files[name]["url"])
    assert hashlib.sha256(data).hexdigest() == files[name]["sha256"].lower(), name
    open(f"{sys.argv[1]}/{name}", "wb").write(data)
    return data
msi = save("Windows SDK for Windows Store Apps Tools-x86_en-us.msi")
for cab in set(re.findall(rb"[0-9a-f]{32}\.cab", msi)):
    save(cab.decode())
PY
mkdir "$tmp/x" "$tmp/run" "$tmp/run/out"
msiextract -C "$tmp/x" "$tmp"/*.msi >/dev/null
find "$tmp/x" -path '*/bin/*/x64/*' \( -name fxc.exe -o -name d3dcompiler_47.dll \) -exec cp {} "$tmp/run" \;
cp "$src/src/shaders.hlsl" "$tmp/run"
docker run --rm -i --platform linux/amd64 -v "$tmp/run:/run1" debian:stable-slim sh -eu <<'SH'
export DEBIAN_FRONTEND=noninteractive WINEDEBUG=-all WINEDLLOVERRIDES="d3dcompiler_47=n;mscoree,mshtml="
{ apt-get update; apt-get install -y --no-install-recommends wine wine64; } >/dev/null 2>&1 </dev/null
cd /run1
for m in quad opaque_quad shadow path_tile underline monochrome_sprite subpixel_sprite polychrome_sprite; do
  for p in vertex:vs fragment:ps; do
    wine fxc.exe /nologo /T "${p#*:}_4_1" /E "${m}_${p%:*}" /Fo "out/${m}_${p#*:}.cso" /O3 shaders.hlsl </dev/null
  done
done
SH
mkdir -p "$out"
cp "$tmp"/run/out/*.cso "$out"/
