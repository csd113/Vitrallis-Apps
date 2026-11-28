"""Collect notices for the exact ARMv7 distribution from the local Cargo cache."""
from pathlib import Path
import json
from html import unescape
import re
import subprocess

app = Path(__file__).resolve().parents[1]
metadata = json.loads(subprocess.check_output([
    "cargo", "metadata", "--locked", "--offline", "--format-version", "1",
    "--filter-platform", "armv7-unknown-linux-gnueabihf",
], cwd=app))
sysroot = Path(subprocess.check_output(["rustc", "--print", "sysroot"], text=True).strip())
with (app / "THIRD_PARTY_LICENSES.txt").open("w") as f:
    rust_licenses = sysroot / "share/doc/rust/COPYRIGHT-library.html"
    rust_notices = {}

    def reference(match):
        terms = unescape(match[1]).strip()
        number = rust_notices.setdefault(terms, len(rust_notices) + 1)
        return f"<p>Full license text: Rust notice {number}</p>"

    index = re.sub(r"<pre[^>]*>(.*?)</pre>", reference, rust_licenses.read_text(), flags=re.S)
    text = unescape(re.sub(r"<[^>]+>", "", index))
    text = "\n".join(line.strip() for line in text.splitlines())
    text = re.sub(r"\n{3,}", "\n\n", text).strip()
    f.write(f"--- Rust standard library and distributed components ---\n{text}\n\n")
    for terms, number in rust_notices.items():
        f.write(f"--- Rust notice {number} ---\n{terms}\n\n")
    groups = {}
    for pkg in sorted(metadata["packages"], key=lambda p: p["name"]):
        if pkg["source"] is None:
            continue
        base = Path(pkg["manifest_path"]).parent
        files = [p for p in sorted(base.iterdir()) if p.is_file()
                 and re.match(r"^(LICEN[CS]E|COPYING|COPYRIGHT|NOTICE)", p.name, re.I)]
        pkg_name = f'{pkg["name"]} {pkg["version"]} ({pkg["license"]})'
        if pkg["name"] == "sdl2-sys":
            wrapper = next(Path(item["manifest_path"]).parent for item in metadata["packages"]
                           if item["name"] == "sdl2")
            files = [wrapper / "LICENSE", base / "SDL/LICENSE.txt"]
        if not files:
            raise SystemExit(f"No local license text in {base}")
        for p in files:
            groups.setdefault(p.read_text().strip(), []).append(f"{pkg_name} / {p.name}")
    for text, subjects in groups.items():
        f.write("--- " + "; ".join(subjects) + " ---\n" + text + "\n\n")
notice = app / "THIRD_PARTY_LICENSES.txt"
text = "\n".join(line.rstrip() for line in notice.read_text().splitlines()).rstrip()
notice.write_text(text + "\n")
