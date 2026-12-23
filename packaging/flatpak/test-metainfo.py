#!/usr/bin/env python3
"""Release metainfo validation must accept only the exact Odea identity."""

import importlib.util
from pathlib import Path
import os
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch
import xml.etree.ElementTree as ET

sys.dont_write_bytecode = True
spec = importlib.util.spec_from_file_location(
    "prepare_metainfo", Path(__file__).with_name("prepare-metainfo.py")
)
metainfo = importlib.util.module_from_spec(spec)
spec.loader.exec_module(metainfo)


class ReleaseMetainfoTests(unittest.TestCase):
    def fixture(self, app_id=metainfo.APP_ID, name="Odea", version="0.8.0", launchable=None):
        if launchable is None:
            launchable = app_id + ".desktop"
        return f"""<component type="desktop-application">
          <id>{app_id}</id><name>{name}</name>
          <launchable type="desktop-id">{launchable}</launchable>
          <description><p>Existing release description.</p></description>
          <releases><release version="{version}" date="2026-09-14" /></releases>
        </component>"""

    def test_accepts_current_identity_without_changing_release_details(self):
        first = metainfo.validate_metainfo(self.fixture(), "0.8.0")
        result = ET.fromstring(first)
        self.assertEqual(result.findtext("id"), metainfo.APP_ID)
        self.assertEqual(result.findtext("launchable"), metainfo.APP_ID + ".desktop")
        self.assertEqual(result.findtext("name"), "Odea")
        self.assertEqual(result.findtext("description/p"), "Existing release description.")
        self.assertEqual(result.find("releases/release").attrib,
                         {"version": "0.8.0", "date": "2026-09-14"})
        self.assertEqual(metainfo.validate_metainfo(first, "0.8.0"), first)

    def test_rejects_non_odea_identities(self):
        cases = [
            self.fixture(app_id="org.example.oldplayer", name="Old Player"),
            self.fixture(app_id="rocks.fastpotify.Fastpotify", name="Fastpotify"),
            self.fixture(name="Fastpotify"),
        ]
        for contents in cases:
            with self.subTest(contents=contents), self.assertRaises(ValueError):
                metainfo.validate_metainfo(contents, "0.8.0")

    def test_rejects_another_version_or_desktop_id(self):
        cases = [
            self.fixture(version="0.8.1"),
            self.fixture(launchable="org.example.oldplayer.desktop"),
        ]
        for contents in cases:
            with self.subTest(contents=contents), self.assertRaises(ValueError):
                metainfo.validate_metainfo(contents, "0.8.0")

    def test_reads_only_exact_odea_metainfo_from_tag_when_owner_differs(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            original = root / "packaging/flatpak" / (metainfo.APP_ID + ".metainfo.xml")
            original.parent.mkdir(parents=True)
            original.write_text(self.fixture())
            def git(*args):
                return subprocess.check_output(["git", *args], cwd=root, stderr=subprocess.DEVNULL)
            git("init")
            git("add", ".")
            git("-c", "user.name=Metadata Test", "-c", "user.email=test@example.invalid",
                "-c", "commit.gpgsign=false", "commit", "-m", "Release fixture")
            git("tag", "v0.8.0")
            original.write_text(self.fixture(version="0.8.1"))
            with patch.dict(os.environ, {"GIT_TEST_ASSUME_DIFFERENT_OWNER": "1"}):
                result = metainfo.release_metainfo(root, "v0.8.0")
            component = ET.fromstring(result)
            self.assertEqual(component.findtext("id"), metainfo.APP_ID)
            self.assertEqual(component.findtext("name"), "Odea")
            self.assertEqual(component.find("releases/release").get("version"), "0.8.0")

    def test_rejects_tag_without_exact_odea_metainfo(self):
        for app_id, name in [("org.example.oldplayer", "Old Player"),
                             ("rocks.fastpotify.Fastpotify", "Fastpotify")]:
            with self.subTest(app_id=app_id), tempfile.TemporaryDirectory() as directory:
                root = Path(directory)
                original = root / "packaging/flatpak" / (app_id + ".metainfo.xml")
                original.parent.mkdir(parents=True)
                original.write_text(self.fixture(app_id=app_id, name=name))
                def git(*args):
                    return subprocess.check_output(["git", *args], cwd=root, stderr=subprocess.DEVNULL)
                git("init")
                git("add", ".")
                git("-c", "user.name=Metadata Test", "-c", "user.email=test@example.invalid",
                    "-c", "commit.gpgsign=false", "commit", "-m", "Release fixture")
                git("tag", "v0.8.0")
                with self.assertRaisesRegex(ValueError, "no Odea"):
                    metainfo.release_metainfo(root, "v0.8.0")


if __name__ == "__main__":
    unittest.main()
