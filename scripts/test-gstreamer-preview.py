#!/usr/bin/env python3
# SPDX-License-Identifier: MPL-2.0
"""Portable regression tests for browser GStreamer inventory preflight."""
import importlib.util
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

spec = importlib.util.spec_from_file_location("stage_gstreamer", Path(__file__).with_name("stage-gstreamer.py"))
media = importlib.util.module_from_spec(spec)
spec.loader.exec_module(media)


class MediaPreflightTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.root = Path(self.tmp.name)
        self.source = self.root / "servo"
        self.source.mkdir()
        self.gst = self.root / "gst"
        (self.gst / "bin").mkdir(parents=True)
        (self.gst / "lib/gstreamer-1.0").mkdir(parents=True)
        self.inspector = self.gst / "bin/gst-inspect-1.0.exe"
        self.inspector.touch()
        self.dll = self.gst / "bin/libbase-1.0-0.dll"
        self.dll.touch()
        self.plugin = self.gst / "lib/gstreamer-1.0/gstfixture.dll"
        self.plugin.touch()

    def test_complete_inventory(self):
        with patch.object(media.subprocess, "check_output", return_value="GStreamer 1.22.8\n"), \
             patch.object(media, "runtime_inventory", return_value=([self.dll.name], [self.plugin.name])):
            result = media.browser_runtime_files(self.source, self.gst)
        self.assertEqual(result, {self.dll.name: self.dll, self.plugin.name: self.plugin})

    def test_wrong_version_rejected(self):
        with patch.object(media.subprocess, "check_output", return_value="GStreamer 1.24.0\n"), \
             patch.object(media, "runtime_inventory") as inventory:
            with self.assertRaisesRegex(RuntimeError, "Runtime differs"):
                media.browser_runtime_files(self.source, self.gst)
            inventory.assert_not_called()

    def test_missing_plugin_rejected(self):
        self.plugin.unlink()
        with patch.object(media.subprocess, "check_output", return_value="GStreamer 1.22.8\n"), \
             patch.object(media, "runtime_inventory", return_value=([self.dll.name], [self.plugin.name])):
            with self.assertRaisesRegex(RuntimeError, "gstfixture.dll"):
                media.browser_runtime_files(self.source, self.gst)

    def test_missing_inspector_rejected(self):
        self.inspector.unlink()
        with patch.object(media.subprocess, "check_output") as command:
            with self.assertRaisesRegex(RuntimeError, "Missing gst-inspect"):
                media.browser_runtime_files(self.source, self.gst)
            command.assert_not_called()

    def test_inventory_path_traversal_rejected(self):
        with self.assertRaisesRegex(RuntimeError, "Unexpected upstream packaging inventory"):
            media.names(["../bad"])


if __name__ == "__main__":
    unittest.main(verbosity=2)
