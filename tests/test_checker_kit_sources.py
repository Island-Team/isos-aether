"""Checker kit source acquisition and descriptor validation with disposable fixtures."""

import hashlib
import json
import subprocess
import tempfile
import unittest
from pathlib import Path
from unittest import mock

from scripts.checker_kit_sources import collect, source_packages, verify_source

VERSION = "1:1.2.3-4ubuntu5"
SOURCE_FILE = "sample_1.2.3.orig.tar.xz"
SOURCE_BYTES = b"fixture source\n"


def source_fixture(directory: Path, name: str = "sample") -> tuple[Path, Path]:
    source = directory / SOURCE_FILE
    source.write_bytes(SOURCE_BYTES)
    descriptor = directory / f"{name}_1.2.3-4ubuntu5.dsc"
    checksum = hashlib.sha256(SOURCE_BYTES).hexdigest()
    descriptor.write_text(
        "-----BEGIN PGP SIGNED MESSAGE-----\nHash: SHA512\n\n"
        f"Source: {name}\nVersion: {VERSION}\n"
        f"Checksums-Sha256:\n {checksum} {len(SOURCE_BYTES)} {source.name}\n"
        "\n-----BEGIN PGP SIGNATURE-----\n\nfixture\n-----END PGP SIGNATURE-----\n",
        encoding="utf-8",
    )
    return descriptor, source


class CheckerKitSourcesTest(unittest.TestCase):
    def test_exact_apt_source_download_and_deterministic_manifest(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            inventory = root / "inventory.json"
            inventory.write_text(
                json.dumps(
                    {
                        "source_packages": [
                            {"name": "other", "version": VERSION},
                            {"name": "sample", "version": VERSION},
                        ]
                    }
                ),
                encoding="utf-8",
            )
            output = root / "output"

            def download(command, *, cwd, check, stdin):
                self.assertIn("APT::Get::AllowUnauthenticated=false", command)
                self.assertIn("Acquire::AllowInsecureRepositories=false", command)
                self.assertEqual(
                    command[-4:],
                    [
                        "source",
                        "--download-only",
                        "--only-source",
                        f"{cwd.name}={VERSION}",
                    ],
                )
                self.assertTrue(check)
                self.assertEqual(stdin, subprocess.DEVNULL)
                source_fixture(cwd, cwd.name)

            with mock.patch(
                "checker_kit_sources.subprocess.run", side_effect=download
            ) as apt:
                collect(inventory, output)
                self.assertEqual(apt.call_count, 2)
            manifest = json.loads((output / "sources.json").read_text())
            packages = manifest["source_packages"]
            self.assertEqual([item["name"] for item in packages], ["other", "sample"])
            for package in packages:
                self.assertEqual(package["version"], VERSION)
                self.assertIn(
                    package["descriptor"], [item["path"] for item in package["files"]]
                )
                for item in package["files"]:
                    content = (output / item["path"]).read_bytes()
                    self.assertEqual(item["size_bytes"], len(content))
                    self.assertEqual(
                        item["sha256"], hashlib.sha256(content).hexdigest()
                    )

    def test_rejects_missing_epoch_and_inexact_or_malformed_members(self):
        def wrong_bytes(_descriptor, source):
            source.write_bytes(b"fixture SOURCe\n")

        def extra_file(_descriptor, source):
            source.with_suffix(".extra").write_text("unexpected")

        def duplicate_member(descriptor, _source):
            text = descriptor.read_text()
            row = text.split("Checksums-Sha256:\n", 1)[1].splitlines()[0]
            descriptor.write_text(text.replace(row, f"{row}\n{row}"))

        def path_escape(descriptor, source):
            descriptor.write_text(
                descriptor.read_text().replace(source.name, f"../{source.name}")
            )

        def symlink_source(_descriptor, source):
            sibling = source.with_suffix(".target")
            source.rename(sibling)
            source.symlink_to(sibling)

        def malformed_checksums(descriptor, _source):
            descriptor.write_text(
                descriptor.read_text().replace(
                    "Checksums-Sha256:", "Checksums-Sha256:\n too-short"
                )
            )

        for mutate, version, reason in [
            (lambda *_: None, "1.2.3-4ubuntu5", "exact source"),
            (wrong_bytes, VERSION, "wrong size or SHA-256"),
            (lambda _, source: source.unlink(), VERSION, "incomplete or extra"),
            (extra_file, VERSION, "incomplete or extra"),
            (duplicate_member, VERSION, "invalid or duplicate source member"),
            (path_escape, VERSION, "invalid or duplicate source member"),
            (symlink_source, VERSION, "regular files"),
            (malformed_checksums, VERSION, "invalid Checksums-Sha256 row"),
        ]:
            with (
                self.subTest(reason=reason),
                tempfile.TemporaryDirectory() as temporary,
            ):
                root = Path(temporary)
                descriptor, source = source_fixture(root)
                mutate(descriptor, source)
                with self.assertRaisesRegex(ValueError, reason):
                    verify_source(root, "sample", version)

    def test_invalid_inventory_or_partial_download_never_commits(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            inventory = root / "inventory.json"
            output = root / "sources"
            item = {"name": "sample", "version": VERSION}
            inventory.write_text(json.dumps({"source_packages": [item, item]}))
            with self.assertRaisesRegex(ValueError, "duplicate Apt source package"):
                source_packages(inventory)
            inventory.write_text('{"source_packages": [], "source_packages": []}')
            with self.assertRaisesRegex(ValueError, "duplicate inventory field"):
                source_packages(inventory)

            inventory.write_text(json.dumps({"source_packages": [item]}))

            def broken_download(command, *, cwd, **_options):
                source_fixture(cwd)
                raise subprocess.CalledProcessError(100, command)

            with (
                mock.patch(
                    "checker_kit_sources.subprocess.run", side_effect=broken_download
                ),
                self.assertRaises(subprocess.CalledProcessError),
            ):
                collect(inventory, output)
            self.assertFalse(output.exists())
            self.assertEqual(list(root.iterdir()), [inventory])


if __name__ == "__main__":
    unittest.main()
