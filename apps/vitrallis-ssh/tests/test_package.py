"""Fast offline checks for the ARMv7 payload and launcher artwork."""
from pathlib import Path
import stat
import struct
import tomllib
import unittest

PACKAGE = Path(__file__).resolve().parents[1]


class NativePackageTests(unittest.TestCase):
    def setUp(self):
        with (PACKAGE / "app.toml").open("rb") as source:
            self.app = tomllib.load(source)

    def test_native_abi_and_executable_mode(self):
        [relative] = self.app["binaries"].values()
        entry = PACKAGE / relative
        data = entry.read_bytes()
        self.assertEqual(self.app["runtime"], "rust")
        self.assertEqual(set(self.app["binaries"]), {"armv7-unknown-linux-gnueabihf"})
        self.assertLessEqual(len(data), 2 * 1024 * 1024)  # catalog v1 file limit
        self.assertEqual(data[:6], b"\x7fELF\x01\x01")
        self.assertEqual(struct.unpack_from("<H", data, 18)[0], 40)  # ARM
        flags = struct.unpack_from("<I", data, 36)[0]
        self.assertEqual(flags & 0xFF000600, 0x05000400)  # EABI5 hard float
        self.assertTrue(entry.stat().st_mode & stat.S_IXUSR)

    def test_same_png_can_supply_app_center_and_launcher(self):
        png = (PACKAGE / "icon.png").read_bytes()
        self.assertEqual(png[:8], b"\x89PNG\r\n\x1a\n")
        self.assertEqual(png[12:16], b"IHDR")
        self.assertEqual(struct.unpack_from(">IIBB", png, 16), (128, 128, 8, 6))
        self.assertTrue((PACKAGE / "assets" / "icon.svg").is_file())

    def test_permissions_and_cargo_identity(self):
        with (PACKAGE / "Cargo.toml").open("rb") as source:
            cargo = tomllib.load(source)
        self.assertEqual(cargo["package"]["version"], self.app["version"])
        self.assertEqual(self.app["permissions"], {"network": True, "audio": False, "storage": True})


if __name__ == "__main__":
    unittest.main()
