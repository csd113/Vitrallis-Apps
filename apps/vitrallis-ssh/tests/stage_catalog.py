"""Prepare this catalog pin for a read-only entry launch without using App Center."""
import argparse
import os
from pathlib import Path
import sys

root = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(root / "tools"))

from catalog_lib import (catalog_metadata, check_app_source, committed_files,
                         load_json, package_files)

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("output", type=Path, help="fresh destination outside the checkout")
args = parser.parse_args()
target = args.output.resolve()
if target.is_relative_to(root):
    parser.error("Choose a destination outside the checkout")

catalog = load_json(root / "apps.json")
catalog_metadata(catalog)
row = next(app for app in catalog["apps"] if app["id"] == "io.vitrallis.ssh")
source = row["source"]
if source["repository"] != "csd113/Vitrallis-Apps":
    parser.error("Unexpected source repository")
check_app_source(row, root)
files = package_files(committed_files(root, source["commit"], source["path"]))
entry = row["binaries"]["armv7-unknown-linux-gnueabihf"]
target.mkdir(exist_ok=False)
for name, data in files.items():
    path = target / name
    path.parent.mkdir(parents=True, exist_ok=True)
    with path.open("xb") as stream:
        stream.write(data)
    path.chmod(0o555 if name == entry else 0o444)
for directory in sorted((p for p in target.rglob("*") if p.is_dir()), reverse=True):
    directory.chmod(0o555)
target.chmod(0o555)
print(os.fspath(target / entry))
