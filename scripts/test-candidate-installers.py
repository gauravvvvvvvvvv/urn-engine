# SPDX-License-Identifier: MPL-2.0
import pathlib
import runpy
import tomllib
import unittest

PATCHES = pathlib.Path(__file__).resolve().parents[1] / "upstream" / "patches"
STORAGE = runpy.run_path(str(PATCHES / "profile-isolation" / "apply.py"))
IPC = runpy.run_path(str(PATCHES / "windows-ipc-bootstrap" / "apply.py"))


class InstallerTests(unittest.TestCase):
    def test_storage_and_ipc_compose(self):
        original = '''
[workspace]
exclude = ["upstream/vendor/servo-net-0.8.0", "upstream/vendor/servo-constellation-0.8.0"]

[patch.crates-io]
servo-net = { path = "upstream/vendor/servo-net-0.8.0" }
servo-constellation = { path = "upstream/vendor/servo-constellation-0.8.0" }
'''
        installed = IPC["root_patch"](STORAGE["root_patch"](original))
        manifest = tomllib.loads(installed)
        for installer in (STORAGE, IPC):
            vendor = installer["VENDOR"]
            self.assertIn(vendor, manifest["workspace"]["exclude"])
            self.assertEqual(manifest["patch"]["crates-io"][installer["NAME"]]["path"], vendor)
            with self.assertRaises(RuntimeError):
                installer["root_patch"](installed)

    def test_refresh_accepts_new_edges_and_rejects_pin_changes(self):
        existing = '''
[[package]]
name = "old"
version = "1.2.3"
source = "registry+https://github.com/rust-lang/crates.io-index"
checksum = "original"
'''
        new_package = existing.replace('"old"', '"new"')
        verify = STORAGE["verify_preserved_registry_pins"]
        verify(existing, existing + new_package)
        for original, changed in (
            ('"1.2.3"', '"1.2.4"'),
            ('"original"', '"different"'),
            ('registry+https://github.com/rust-lang/crates.io-index', 'registry+https://other.invalid'),
        ):
            with self.subTest(changed=changed), self.assertRaises(RuntimeError):
                verify(existing, existing.replace(original, changed) + new_package)


if __name__ == "__main__":
    unittest.main()
