#!/usr/bin/env python3
"""Export a deterministic standalone PocketCHIP package from a Vitrallis-Apps commit."""
import argparse
import gzip
import io
from pathlib import Path
import sys
import tarfile

from catalog_lib import Invalid, ROOT, committed_files, manifest, package_files, require


APP_ID = 'io.vitrallis.liminalrust'
APP_PATH = 'apps/places-pocketchip'
TARGET = 'armv7-unknown-linux-gnueabihf'


def archive(files, output):
    info = manifest(files, APP_PATH)
    require(info['id'] == APP_ID, APP_PATH, 'unexpected app ID')
    require(info['runtime'] == 'rust' and set(info['binaries']) == {TARGET},
            APP_PATH, 'expected only the native PocketCHIP target')
    root = f"pocketchip-places-v{info['version']}"
    with gzip.GzipFile(filename='', fileobj=output, mode='wb', mtime=0) as compressed:
        with tarfile.open(fileobj=compressed, mode='w', format=tarfile.USTAR_FORMAT) as tar:
            for path, data in sorted(package_files(files).items()):
                item = tarfile.TarInfo(f'{root}/{path}')
                item.mode = 0o755 if path == info['binaries'][TARGET] else 0o644
                item.size = len(data)
                tar.addfile(item, io.BytesIO(data))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--commit', required=True, help='full SHA of the source commit')
    parser.add_argument('--output', required=True, type=Path, help='new .tar.gz outside the app source')
    args = parser.parse_args()
    try:
        files = committed_files(ROOT, args.commit, APP_PATH)
        require(not args.output.resolve().is_relative_to((ROOT / APP_PATH).resolve()),
                args.output, 'output must be outside the app source')
        # Stage bytes before creating the output so a validation failure leaves no artifact.
        output = io.BytesIO()
        archive(files, output)
        with args.output.open('xb') as handle:
            handle.write(output.getbuffer())
    except (Invalid, OSError, ValueError) as error:
        print(f'ERROR: {error}', file=sys.stderr)
        return 1
    return 0


if __name__ == '__main__':
    sys.exit(main())
