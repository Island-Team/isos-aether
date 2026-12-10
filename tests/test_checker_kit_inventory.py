"""Exercise verification against the installed package checksums."""

import hashlib
import tempfile
import unittest
import zipfile
from pathlib import Path
from unittest.mock import patch

from scripts import checker_kit_inventory as inventory


class StdlibInventoryTest(unittest.TestCase):
    def test_matching_untrusted_zip_and_host_bytes_do_not_override_dpkg_checksum(self):
        owner = "libpython3.12-minimal:amd64"
        binary = inventory.Package(
            "libpython3.12-minimal", "amd64", "3.12.3-1", "python3.12", "3.12.3-1"
        )
        original = b"answer = 42\n"
        altered = b"answer = 17\n"
        checksum = hashlib.md5(original, usedforsecurity=False).hexdigest()
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            stdlib = root / "stdlib"
            stdlib.mkdir()
            module = stdlib / "probe.py"
            module.write_bytes(original)
            archive = root / "python312.zip"
            with zipfile.ZipFile(archive, "w") as sink:
                sink.writestr(module.name, original)

            with (
                patch.object(inventory, "owners", return_value={module: owner}),
                patch.object(inventory, "package", return_value=binary),
                patch.object(
                    inventory, "package_checksums", return_value={module: checksum}
                ),
            ):
                records, used = inventory.verify_stdlib(
                    archive.read_bytes(), stdlib, binary
                )
                self.assertEqual(records[0]["sha256"], inventory.digest(original))
                self.assertEqual(used, {owner})

                with zipfile.ZipFile(archive, "w") as sink:
                    sink.writestr(module.name, altered)
                with self.assertRaisesRegex(ValueError, "ZIP bytes differ"):
                    inventory.verify_stdlib(archive.read_bytes(), stdlib, binary)

                module.write_bytes(altered)
                with self.assertRaisesRegex(
                    ValueError, "installed package checksum mismatch"
                ):
                    inventory.verify_stdlib(archive.read_bytes(), stdlib, binary)


if __name__ == "__main__":
    unittest.main()
