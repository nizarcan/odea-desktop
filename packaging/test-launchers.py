"""Exercise Flatpak and native launcher installs for Odea and non-Odea payloads.

Uses the actual Flatpak install commands, without compiling or launching the app. Ruby provides the existing YAML parser; no Python packages.
"""
import configparser
import json
from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest

ROOT = Path(__file__).resolve().parent.parent
APP_ID = "io.github.nizarcan.Odea"
ODEA_DESKTOP = ROOT / "packaging/applications/odea.desktop"
ODEA_ICON = ROOT / "packaging/icons/odea.svg"
FASTPOTIFY_DESKTOP = ROOT / "packaging/fixtures/fastpotify-0.8.0.desktop"
OLDPLAYER_DESKTOP = """[Desktop Entry]
Type=Application
Version=1.0
Name=Old Player
GenericName=Music Player
Comment=An old music client
Exec=oldplayer
Terminal=false
Categories=AudioVideo;Audio;Player;Music;
Keywords=music;player;
Icon=oldplayer
StartupNotify=true
StartupWMClass=oldplayer
"""


def yaml(path):
    return json.loads(subprocess.check_output([
        "ruby", "-rjson", "-ryaml", "-e",
        "puts JSON.generate(YAML.safe_load_file(ARGV.fetch(0), aliases: false))", str(path),
    ], text=True))


def write_binary(path, label):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(f"#!/bin/sh\n# {label}\n")
    path.chmod(0o755)


def payload(root, binary_name="odea", desktop_source=ODEA_DESKTOP,
            desktop_name="odea", icon_name="odea"):
    (root / "packaging/applications").mkdir(parents=True)
    (root / "packaging/icons").mkdir(parents=True)
    shutil.copyfile(desktop_source, root / f"packaging/applications/{desktop_name}.desktop")
    shutil.copyfile(ODEA_ICON, root / f"packaging/icons/{icon_name}.svg")
    if binary_name:
        write_binary(root / binary_name, binary_name)
        write_binary(root / "target/release" / binary_name, binary_name)
    for name in ["LICENSE", "README.md"]:
        shutil.copyfile(ROOT / name, root / name)
    shutil.copytree(ROOT / "contrib/omarchy", root / "contrib/omarchy")
    (root / "packaging/flatpak").mkdir()
    shutil.copyfile(ROOT / "packaging/flatpak" / f"{APP_ID}.metainfo.xml",
                    root / "packaging/flatpak" / f"{APP_ID}.metainfo.xml")


def run_install(config, source, app):
    commands = [c for c in config["modules"][-1]["build-commands"] if not c.startswith("cargo ")]
    command = "\n".join(c.replace("/app/", str(app) + "/") for c in commands)
    return subprocess.run(["bash", "-euc", command], cwd=source, capture_output=True, text=True)


class LauncherInstallTest(unittest.TestCase):
    def check_launcher(self, prefix):
        entries = list((prefix / "share/applications").glob("*.desktop"))
        self.assertEqual([p.name for p in entries], [APP_ID + ".desktop"])
        parser = configparser.ConfigParser(interpolation=None)
        parser.read(entries[0])
        entry = parser["Desktop Entry"]
        self.assertEqual(entry["Name"], "Odea")
        self.assertEqual(entry["Exec"], "odea")
        self.assertEqual(entry["Icon"], APP_ID)
        self.assertEqual(entry["StartupWMClass"], APP_ID)
        self.assertNotIn("MimeType", entry)
        icons = list((prefix / "share/icons/hicolor/scalable/apps").glob("*.svg"))
        self.assertEqual([p.name for p in icons], [APP_ID + ".svg"])
        self.assertEqual(icons[0].read_bytes(), ODEA_ICON.read_bytes())
        installed = prefix / "bin/odea"
        self.assertFalse(installed.is_symlink())
        self.assertTrue(installed.is_file())
        self.assertEqual(installed.read_text(), "#!/bin/sh\n# odea\n")
        self.assertEqual([p.name for p in (prefix / "bin").iterdir()], ["odea"])
        self.assertEqual([p.name for p in (prefix / "share/licenses").iterdir()], ["odea"])
        self.assertTrue((prefix / "share/licenses/odea/LICENSE").is_file())

    def test_flatpak_install_commands_keep_app_id_and_icon_aligned(self):
        for manifest in [f"{APP_ID}.yml", f"{APP_ID}.bundle.yml"]:
            config = yaml(ROOT / "packaging/flatpak" / manifest)
            self.assertEqual(config["id"], APP_ID)
            self.assertEqual(config["command"], "odea")
            self.assertEqual(config["modules"][-1]["name"], "odea")
            with self.subTest(manifest=manifest), tempfile.TemporaryDirectory() as directory:
                root = Path(directory)
                payload(root / "source")
                result = run_install(config, root / "source", root / "app")
                self.assertEqual(result.returncode, 0, result.stderr)
                self.check_launcher(root / "app")

    def test_flatpak_rejects_non_odea_payloads(self):
        cases = [
            ("oldplayer", OLDPLAYER_DESKTOP, None),
            ("fastpotify", None, FASTPOTIFY_DESKTOP),
        ]
        for manifest in [f"{APP_ID}.yml", f"{APP_ID}.bundle.yml"]:
            config = yaml(ROOT / "packaging/flatpak" / manifest)
            for name, desktop_text, desktop_fixture in cases:
                with self.subTest(manifest=manifest, payload=name), tempfile.TemporaryDirectory() as directory:
                    root = Path(directory)
                    if desktop_fixture is not None:
                        desktop_source = desktop_fixture
                    else:
                        desktop_source = root / f"{name}.desktop"
                        desktop_source.write_text(desktop_text)
                    payload(root / "source", binary_name=name,
                            desktop_source=desktop_source, desktop_name=name, icon_name=name)
                    result = run_install(config, root / "source", root / "app")
                    self.assertNotEqual(result.returncode, 0, f"{name} payload was accepted")

    def test_flatpak_rejects_mismatched_odea_payload_parts(self):
        cases = [
            ("binary", {"binary_name": "oldplayer", "desktop_source": ODEA_DESKTOP,
                        "desktop_name": "odea", "icon_name": "odea"}),
            ("launcher", {"binary_name": "odea", "desktop_source": FASTPOTIFY_DESKTOP,
                          "desktop_name": "fastpotify", "icon_name": "odea"}),
            ("icon", {"binary_name": "odea", "desktop_source": ODEA_DESKTOP,
                      "desktop_name": "odea", "icon_name": "oldplayer"}),
        ]
        for manifest in [f"{APP_ID}.yml", f"{APP_ID}.bundle.yml"]:
            config = yaml(ROOT / "packaging/flatpak" / manifest)
            for part, options in cases:
                with self.subTest(manifest=manifest, part=part), tempfile.TemporaryDirectory() as directory:
                    root = Path(directory)
                    payload(root / "source", **options)
                    result = run_install(config, root / "source", root / "app")
                    self.assertNotEqual(result.returncode, 0, f"{part} mismatch was accepted")

    def test_native_manifest_requires_exact_odea_files(self):
        config = yaml(ROOT / "native-packages.yaml")
        self.assertEqual(config["nfpm"]["name"], "odea")
        entries = config["nfpm"]["contents"]
        expected = {
            "@PAYLOAD@/*-v@VERSION@-@TARGET@/odea": "/usr/bin/",
            "@PAYLOAD@/*-v@VERSION@-@TARGET@/packaging/applications/odea.desktop": "/usr/share/applications/",
            "@PAYLOAD@/*-v@VERSION@-@TARGET@/packaging/icons/odea.svg": "/usr/share/icons/hicolor/scalable/apps/",
        }
        by_src = {entry["src"]: entry for entry in entries}
        for src, dst in expected.items():
            self.assertIn(src, by_src)
            self.assertEqual(by_src[src]["dst"], dst)
        for entry in entries:
            if entry["src"].startswith("@PAYLOAD@"):
                self.assertNotIn("*", entry["src"].rsplit("/", 1)[-1])
                self.assertTrue(entry["dst"].endswith("/"))
            else:
                self.assertTrue((ROOT / entry["src"]).exists(), entry["src"])

    def test_native_manifest_matches_only_odea_payloads(self):
        config = yaml(ROOT / "native-packages.yaml")
        entries = [entry for entry in config["nfpm"]["contents"]
                   if entry["src"].startswith("@PAYLOAD@")]
        self.assertEqual(len(entries), 5)

        def patterns(root, selected):
            return {
                entry["src"]: list(root.glob(
                    entry["src"].replace("@PAYLOAD@/", "")
                    .replace("@VERSION@", "9.8.7").replace("@TARGET@", "linux-amd64")
                ))
                for entry in selected
            }

        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            payload(root / "odea-v9.8.7-linux-amd64")
            for src, files in patterns(root, entries).items():
                self.assertEqual(len(files), 1, src)
                if "/packaging/" in src or src.endswith("/odea"):
                    self.assertEqual(files[0].name, src.rsplit("/", 1)[-1])

        odea_entries = [entry for entry in entries if entry["src"].endswith((
            "/odea", "/packaging/applications/odea.desktop", "/packaging/icons/odea.svg",
        ))]
        self.assertEqual(len(odea_entries), 3)
        cases = [
            ("oldplayer", OLDPLAYER_DESKTOP, None),
            ("fastpotify", None, FASTPOTIFY_DESKTOP),
        ]
        for name, desktop_text, desktop_fixture in cases:
            with self.subTest(payload=name), tempfile.TemporaryDirectory() as directory:
                root = Path(directory)
                if desktop_fixture is not None:
                    desktop_source = desktop_fixture
                else:
                    desktop_source = root / f"{name}.desktop"
                    desktop_source.write_text(desktop_text)
                payload(root / f"{name}-v9.8.7-linux-amd64", binary_name=name,
                        desktop_source=desktop_source, desktop_name=name, icon_name=name)
                for src, files in patterns(root, odea_entries).items():
                    self.assertEqual(files, [], f"{name} payload matched {src}")


if __name__ == "__main__":
    unittest.main()
