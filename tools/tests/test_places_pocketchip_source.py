"""PocketCHIP can stage its exact catalog payload from Vitrallis-Apps alone."""
import io
from pathlib import Path
import sys
import tarfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from catalog_lib import ROOT, check_app_source, committed_files, load_json, package_files
from package_places_pocketchip import APP_ID, APP_PATH, TARGET, archive


class PocketCHIPSourceTests(unittest.TestCase):
    def test_local_catalog_and_standalone_payload(self):
        catalog = load_json(ROOT / 'apps.json')
        entry = next(app for app in catalog['apps'] if app['id'] == APP_ID)
        source = entry['source']
        self.assertEqual(source['repository'], 'csd113/Vitrallis-Apps')
        self.assertEqual(source['path'], APP_PATH)
        check_app_source(entry, ROOT)
        files = committed_files(ROOT, source['commit'], APP_PATH)
        first, second = io.BytesIO(), io.BytesIO()
        archive(files, first)
        archive(files, second)
        self.assertEqual(first.getvalue(), second.getvalue())
        expected = package_files(files)
        prefix = f"pocketchip-places-v{entry['version']}/"
        binary = entry['binaries'][TARGET]
        with tarfile.open(fileobj=io.BytesIO(first.getvalue()), mode='r:gz') as package:
            seen = set()
            for item in package:
                self.assertTrue(item.isfile())
                self.assertTrue(item.name.startswith(prefix))
                path = item.name.removeprefix(prefix)
                self.assertNotIn(path, seen)
                seen.add(path)
                self.assertEqual(package.extractfile(item).read(), expected[path])
                self.assertEqual(item.mode, 0o755 if path == binary else 0o644)
            self.assertEqual(seen, set(expected))
