#!/usr/bin/env python3
"""Inline the repository's existing PocketCHIP editor for offline browser use."""
from pathlib import Path
import argparse
import base64
import io
import json
import re
import zipfile

HERE = Path(__file__).resolve().parent
APP = HERE.parents[1]
SOURCE = APP.parents[1] / "source/places-pocketchip/level-editor"


def inline_data(name: str) -> str:
    value = json.loads((APP / "assets" / name).read_text(encoding="utf-8"))
    if name == "catalog.json":
        # The JS renderer has its own material table; this loader only consumes placeables.
        value = {"assets": [item for item in value["assets"] if item["asset_type"] in ("prop", "entity")]}
    return json.dumps(value, separators=(",", ":"), ensure_ascii=True).replace("<", r"\u003c")


def compressed_proxies() -> str:
    """Keep the derived 3D proxy data off the critical JS parse path."""
    out = io.BytesIO()
    with zipfile.ZipFile(out, "w") as archive:
        archive.writestr(zipfile.ZipInfo("proxies.json"), inline_data("prop_proxies.json"),
                         compress_type=zipfile.ZIP_DEFLATED, compresslevel=9)
    data = out.getvalue()
    return json.dumps(base64.b64encode(data).decode("ascii"))


def build() -> str:
    template = (SOURCE / "index.html").read_text(encoding="utf-8")
    css = (SOURCE / "css/editor.css").read_text(encoding="utf-8")
    css += "\n" + (HERE / "portable.css").read_text(encoding="utf-8")
    template = template.replace('<link rel="stylesheet" href="css/editor.css">', f"<style>\n{css}\n</style>")
    template = template.replace('>Save</button>', '>Export JSON</button>', 1)
    template = template.replace('>Validate</button>', '>Check level</button>', 1)
    template = template.replace('>▶ Play / Test</button>', '>Send to PocketCHIP</button>', 1)
    template = template.replace('class="btn btn-accent" id="btn-play"', 'class="btn" id="btn-play"', 1)
    template = template.replace(
        '<div class="topbar-spacer"></div>',
        '<details class="portable-more" id="portable-more"><summary class="btn">More</summary>'
        '<div class="portable-more-panel" id="portable-more-panel"></div></details>'
        '<div class="topbar-spacer"></div>',
        1,
    )
    template = template.replace('<div class="workspace">', """<div class="portable-bar"><details id="portable-guide" class="portable-guide">
      <summary>Build your first level</summary>
      <ol>
        <li>Start with the furnished room, or choose <strong>Room</strong> and drag out a new space.</li>
        <li>Use <strong>Door</strong> on a wall and place <strong>Spawn</strong> on open floor.</li>
        <li>Choose <strong>Check level</strong>, then <strong>Export JSON</strong>.</li>
        <li>Keyboard: focus the plan, move with the arrow keys, and use <kbd>Enter</kbd> to place or set both corners. Use <kbd>Esc</kbd> to cancel.</li>
      </ol>
    </details><button class="btn" type="button" id="portable-draft" hidden>Recover draft</button></div>
    <div class="workspace">""", 1)
    template = template.replace('</body>', """<dialog id="portable-dialog" class="portable-dialog" aria-labelledby="portable-dialog-title">
  <h2 id="portable-dialog-title">Level check</h2>
  <p id="portable-summary"></p>
  <ul id="portable-check-list"></ul>
  <ol id="portable-transfer-steps" hidden>
    <li>Export the JSON file below.</li>
    <li>On PocketCHIP, choose <strong>Import Level</strong> and open its pairing address on this device.</li>
    <li>Choose the exported file. After it loads, pick the new level in <strong>Level Select</strong>.</li>
    <li>Offline, copy it into the game's <code>AppData/import/</code> folder and choose <strong>Level Select → Import Levels</strong>.</li>
  </ol>
  <form method="dialog" class="portable-dialog-actions">
    <button class="btn" autofocus>Back to editor</button>
    <button class="btn btn-primary" type="button" id="portable-export">Export JSON</button>
  </form>
</dialog>
</body>""", 1)
    template = template.replace(
        '<canvas id="canvas-2d"></canvas>',
        '<canvas id="canvas-2d" tabindex="0" aria-label="Level plan. Arrow keys move the marker. Enter places or sets a corner."></canvas>'
        '<span id="portable-plan-cursor" aria-hidden="true" hidden></span>',
        1,
    )
    template = template.replace(
        '<button class="mini-btn" id="btn-fit"',
        '<button class="mini-btn" type="button" id="portable-pan" aria-pressed="false">Pan</button>'
        '<button class="mini-btn" id="btn-fit"',
        1,
    )
    assets = f"<script>window.placesPortableCatalog={inline_data('catalog.json')};"
    assets += f"window.placesPortableProxyZip={compressed_proxies()};</script>"

    def bundle(match: re.Match) -> str:
        script_path = match.group(1)
        script = (SOURCE / script_path).read_text(encoding="utf-8")
        if script_path == "js/props.js":
            script = script.replace(
                "async function loadPropCatalog(urls, fetchImpl) {",
                "async function loadPropCatalog(urls, fetchImpl) {\n"
                "    if (window.placesPortableCatalog) return PropCatalog.fromJSON(window.placesPortableCatalog);",
            ).replace(
                "async function loadPropProxies(urls, fetchImpl) {",
                "async function loadPropProxies(urls, fetchImpl) {\n"
                "    if (window.placesPortableProxyZip) {\n"
                "      await new Promise(resolve => window.requestIdleCallback\n"
                "        ? window.requestIdleCallback(resolve, {timeout: 250}) : setTimeout(resolve, 0));\n"
                "      const zip = await JSZip.loadAsync(window.placesPortableProxyZip, {base64: true});\n"
                "      return PropProxies.fromJSON(JSON.parse(await zip.file('proxies.json').async('string')));\n"
                "    }",
            )
        script = re.sub(r"</script", r"<\\/script", script, flags=re.IGNORECASE)
        script = re.sub(r"(?m)^[ \t]+$", "", script)
        return f"<script>\n/* {script_path} */\n{script}\n</script>"

    bundled = re.sub(r'<script src="(js/[a-z0-9.]+)"></script>', bundle, template)
    bundled = bundled.replace("</head>", f"{assets}\n</head>", 1)
    shell = (HERE / "portable.js").read_text(encoding="utf-8")
    bundled = bundled.replace("</body>", f"<script>\n{shell}\n</script>\n</body>", 1)
    return "<!-- Generated by build_portable.py from the checked-in PocketCHIP editor. -->\n" + bundled


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    output = HERE / "index.html"
    payload = build()
    if args.check:
        if output.read_text(encoding="utf-8") != payload:
            raise SystemExit("Portable editor differs from its checked-in sources")
    else:
        output.write_text(payload, encoding="utf-8")


if __name__ == "__main__":
    main()
