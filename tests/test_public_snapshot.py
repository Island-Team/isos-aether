"""Check that the public snapshot receipt binds only tracked source bytes and modes."""

from __future__ import annotations

import json
import os
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).resolve().parents[1] / "scripts/check_public_snapshot.py"


def git(root: Path, *args: str) -> None:
    subprocess.run(["git", "-C", str(root), *args], check=True, capture_output=True)


class PublicSnapshotTest(unittest.TestCase):
    def test_tracked_contents_and_mode_must_match(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            private, public = root / "private", root / "public"
            for checkout in (private, public):
                checkout.mkdir()
                git(checkout, "init", "-q")
                (checkout / "source.txt").write_text("reviewed\n")
                (checkout / "ignored.log").write_text("different local state\n")
                (checkout / ".gitignore").write_text("ignored.log\n")
                git(checkout, "add", "source.txt", ".gitignore")
            git(
                private,
                "-c",
                "user.name=Snapshot Test",
                "-c",
                "user.email=snapshot@example.invalid",
                "commit",
                "-qm",
                "Reviewed private source",
            )
            (public / "ignored.log").write_text("another local state\n")
            receipt = root / "receipt.json"

            def compare() -> subprocess.CompletedProcess[str]:
                return subprocess.run(
                    [
                        sys.executable,
                        str(SCRIPT),
                        str(private),
                        str(public),
                        "--output",
                        str(receipt),
                    ],
                    capture_output=True,
                    text=True,
                    check=False,
                )

            self.assertEqual(compare().returncode, 0)
            result = json.loads(receipt.read_text())
            self.assertTrue(result["matched"])
            self.assertEqual(list(result["private"]), [".gitignore", "source.txt"])
            (public / "source.txt").write_text("changed\n")
            git(public, "add", "source.txt")
            self.assertEqual(compare().returncode, 1)
            self.assertEqual(json.loads(receipt.read_text())["changed"], ["source.txt"])
            allowed = subprocess.run(
                [
                    sys.executable,
                    str(SCRIPT),
                    str(private),
                    str(public),
                    "--output",
                    str(receipt),
                    "--allow-changed",
                    "source.txt",
                ],
                capture_output=True,
                text=True,
                check=False,
            )
            self.assertEqual(allowed.returncode, 0)
            self.assertEqual(
                json.loads(receipt.read_text())["allowed_public_overlays"],
                ["source.txt"],
            )
            (public / "source.txt").write_text("reviewed\n")
            git(public, "add", "source.txt")
            os.chmod(public / "source.txt", 0o755)
            self.assertNotEqual(compare().returncode, 0)

    def test_only_declared_private_example_may_be_omitted(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            private, public = root / "private", root / "public"
            for checkout in (private, public):
                checkout.mkdir()
                git(checkout, "init", "-q")
                (checkout / "source.txt").write_text("same\n")
                git(checkout, "add", "source.txt")
            example = Path("private-only/inspection.cpp")
            (private / example).parent.mkdir(parents=True)
            (private / example).write_text("private skill\n")
            git(private, "add", str(example))
            git(
                private,
                "-c",
                "user.name=Snapshot Test",
                "-c",
                "user.email=snapshot@example.invalid",
                "commit",
                "-qm",
                "Reviewed private source",
            )
            receipt = root / "receipt.json"

            def compare() -> subprocess.CompletedProcess[str]:
                return subprocess.run(
                    [
                        sys.executable,
                        str(SCRIPT),
                        str(private),
                        str(public),
                        "--output",
                        str(receipt),
                        "--exclude-private-prefix",
                        "private-only/",
                        "--reject-public-text",
                        "private skill",
                    ],
                    capture_output=True,
                    text=True,
                    check=False,
                )

            self.assertEqual(compare().returncode, 0)
            self.assertEqual(
                json.loads(receipt.read_text())["excluded_private_paths"],
                [example.as_posix()],
            )
            (public / example).parent.mkdir(parents=True)
            (public / example).write_text("private skill\n")
            git(public, "add", str(example))
            self.assertNotEqual(compare().returncode, 0)
            git(public, "rm", "-q", "-f", str(example))
            (public / "untracked.txt").write_text("copied but not staged\n")
            failed = compare()
            self.assertNotEqual(failed.returncode, 0)
            self.assertIn("stage or remove untracked files", failed.stderr)


class PublicSnapshotHardeningTest(unittest.TestCase):
    def prepare(self, *, public_commit: bool = False) -> tuple[Path, Path, Path]:
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        root = Path(temporary.name)
        private, public = root / "private", root / "public"
        for checkout in (private, public):
            checkout.mkdir()
            git(checkout, "init", "-q")
            git(checkout, "config", "user.name", "Snapshot Test")
            git(checkout, "config", "user.email", "snapshot@example.invalid")
            (checkout / "source.txt").write_text("reviewed\n")
            (checkout / "assets").mkdir()
            (checkout / "assets" / "sample.txt").write_text("tracked sample\n")
            (checkout / ".gitignore").write_text("ignored.txt\n")
            (checkout / "ignored.txt").write_text("local state\n")
            git(checkout, "add", ".")
        git(private, "commit", "-qm", "Reviewed private source")
        if public_commit:
            git(public, "commit", "-qm", "Independent public history")
        return private, public, root / "receipt.json"

    def compare(
        self, private: Path, public: Path, receipt: Path, *options: str
    ) -> subprocess.CompletedProcess[str]:
        return subprocess.run(
            [
                sys.executable,
                str(SCRIPT),
                str(private),
                str(public),
                "--output",
                str(receipt),
                *options,
            ],
            text=True,
            capture_output=True,
            check=False,
        )

    def assert_rejected(
        self, private: Path, public: Path, receipt: Path, message: str, *options: str
    ) -> None:
        result = self.compare(private, public, receipt, *options)
        self.assertNotEqual(result.returncode, 0, result.stdout)
        self.assertIn(message, result.stderr)

    def test_receipt_binds_reviewed_commit_and_uncommitted_public_index(self) -> None:
        private, public, receipt = self.prepare()
        result = self.compare(private, public, receipt)
        self.assertEqual(result.returncode, 0, result.stderr)
        data = json.loads(receipt.read_text())
        self.assertEqual(
            data["source_commit"],
            subprocess.check_output(
                ["git", "-C", str(private), "rev-parse", "HEAD"], text=True
            ).strip(),
        )
        self.assertIsNone(data["public_commit"])
        self.assertEqual(data["public_index_tree"], data["private_index_tree"])

    def test_independent_public_history_can_receive_staged_snapshot(self) -> None:
        private, public, receipt = self.prepare(public_commit=True)
        (public / "source.txt").write_text("previous public content\n")
        git(public, "add", ".")
        git(public, "commit", "-qm", "Previous public release")
        (public / "source.txt").write_text("reviewed\n")
        git(public, "add", ".")
        result = self.compare(private, public, receipt)
        self.assertEqual(result.returncode, 0, result.stderr)

    def test_public_remote_refs_fetched_into_private_do_not_merge_source_histories(
        self,
    ) -> None:
        private, public, receipt = self.prepare(public_commit=True)
        git(private, "remote", "add", "public", str(public))
        git(private, "fetch", "-q", "public")
        result = self.compare(private, public, receipt)
        self.assertEqual(result.returncode, 0, result.stderr)

    def test_private_ancestry_on_a_secondary_public_ref_is_rejected(self) -> None:
        private, public, receipt = self.prepare(public_commit=True)
        git(public, "fetch", "-q", str(private), "HEAD:refs/archive/private")
        self.assert_rejected(private, public, receipt, "share reachable commit history")

    def test_same_or_nested_roots_and_shared_git_history_are_rejected(self) -> None:
        private, public, receipt = self.prepare()
        self.assert_rejected(private, private, receipt, "distinct and nonnested")
        self.assert_rejected(
            private, private / "assets", receipt, "distinct and nonnested"
        )
        shutil.rmtree(public)
        subprocess.run(["git", "clone", "-q", str(private), str(public)], check=True)
        self.assert_rejected(private, public, receipt, "share reachable commit history")

    def test_private_source_without_reviewed_head_is_rejected(self) -> None:
        private, public, receipt = self.prepare()
        git(private, "update-ref", "-d", "HEAD")
        self.assert_rejected(
            private, public, receipt, "private source must have a reviewed HEAD commit"
        )

    def test_staged_private_changes_require_a_new_reviewed_commit(self) -> None:
        private, public, receipt = self.prepare()
        (private / "source.txt").write_text("new source\n")
        git(private, "add", ".")
        self.assert_rejected(private, public, receipt, "reviewed HEAD must match")

    def test_unstaged_bytes_cannot_hide_staged_content_on_either_side(self) -> None:
        for side in ("private", "public"):
            with self.subTest(side=side):
                private, public, receipt = self.prepare()
                checkout = private if side == "private" else public
                (checkout / "source.txt").write_text("unstaged content\n")
                self.assert_rejected(
                    private, public, receipt, "worktree bytes differ from staged index"
                )
        private, public, receipt = self.prepare()
        (public / "source.txt").write_text("staged unexpected content\n")
        git(public, "add", ".")
        (public / "source.txt").write_text("reviewed\n")
        self.assert_rejected(
            private, public, receipt, "worktree bytes differ from staged index"
        )

    def test_receipt_cannot_overwrite_source_or_resolve_through_alias_into_it(
        self,
    ) -> None:
        private, public, receipt = self.prepare()
        for checkout in (private, public):
            self.assert_rejected(
                private, public, checkout / "source.txt", "outside both source trees"
            )
            self.assertEqual((checkout / "source.txt").read_text(), "reviewed\n")
        alias = receipt.parent / "alias"
        alias.symlink_to(public, target_is_directory=True)
        self.assert_rejected(
            private, public, alias / "receipt.json", "outside both source trees"
        )

    def test_external_receipt_hardlink_is_replaced_without_changing_either_source(
        self,
    ) -> None:
        for side in ("private", "public"):
            with self.subTest(side=side):
                private, public, receipt = self.prepare()
                source = (private if side == "private" else public) / "source.txt"
                receipt.hardlink_to(source)
                self.assertTrue(receipt.samefile(source))
                result = self.compare(private, public, receipt)
                self.assertEqual(result.returncode, 0, result.stderr)
                self.assertTrue(json.loads(receipt.read_text())["matched"])
                self.assertFalse(receipt.samefile(source))
                self.assertEqual((private / "source.txt").read_text(), "reviewed\n")
                self.assertEqual((public / "source.txt").read_text(), "reviewed\n")

    def add_links(self, private: Path, public: Path, links: dict[str, str]) -> None:
        for checkout in (private, public):
            for name, target in links.items():
                path = checkout / name
                path.parent.mkdir(parents=True, exist_ok=True)
                path.symlink_to(target)
            git(checkout, "add", ".")
        git(private, "commit", "-qm", "Reviewed link declarations")

    def test_tracked_file_directory_and_chained_relative_links_are_allowed(
        self,
    ) -> None:
        private, public, receipt = self.prepare()
        self.add_links(
            private,
            public,
            {
                "file": "source.txt",
                "directory": "assets",
                "chain": "directory/sample.txt",
            },
        )
        result = self.compare(private, public, receipt)
        self.assertEqual(result.returncode, 0, result.stderr)

    def test_unsafe_link_targets_are_rejected(self) -> None:
        cases = [
            ({"bad": "/absolute/outside"}, "absolute public symlink"),
            ({"bad": "../outside"}, "escapes tracked tree"),
            ({"bad": "missing"}, "target is not tracked"),
            ({"bad": "ignored.txt"}, "target is not tracked"),
            ({"one": "two", "two": "one"}, "cycle or excessive chain"),
            ({"assets/back": ".."}, "directory cycle"),
            ({"assets/a": "../other", "other/b": "../assets"}, "directory cycle"),
        ]
        for links, message in cases:
            with self.subTest(links=links):
                private, public, receipt = self.prepare()
                self.add_links(private, public, links)
                self.assert_rejected(private, public, receipt, message)

    def test_link_to_excluded_private_target_is_rejected(self) -> None:
        private, public, receipt = self.prepare()
        (private / "private-only").mkdir()
        (private / "private-only" / "source.txt").write_text("private\n")
        self.add_links(private, public, {"bad": "private-only/source.txt"})
        self.assert_rejected(
            private,
            public,
            receipt,
            "target is not tracked",
            "--exclude-private-prefix",
            "private-only/",
        )

    def test_directory_replaced_by_untracked_external_symlink_is_rejected(self) -> None:
        private, public, receipt = self.prepare()
        outside = receipt.parent / "outside"
        shutil.move(public / "assets", outside)
        (public / "assets").symlink_to(outside, target_is_directory=True)
        self.assert_rejected(
            private, public, receipt, "stage or remove untracked files"
        )

    def test_default_private_policy_excludes_credentials_and_roadmaps(self) -> None:
        private, public, receipt = self.prepare()
        (private / ".env").write_text("TEST_KEY=synthetic-local-value\n")
        (private / "roadmap.md").write_text("private plans\n")
        git(private, "add", ".env", "roadmap.md")
        git(private, "commit", "-qm", "Reviewed private inputs")
        result = self.compare(private, public, receipt)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(
            json.loads(receipt.read_text())["excluded_private_paths"],
            [".env", "roadmap.md"],
        )
        (public / ".env").write_text("TEST_KEY=synthetic-local-value\n")
        git(public, "add", ".env")
        result = self.compare(private, public, receipt)
        self.assertNotEqual(result.returncode, 0)
        self.assertIn(
            "excluded_path", json.loads(receipt.read_text())["public_policy_errors"][0]
        )
        self.assertNotIn(
            "synthetic-local-value", result.stdout + result.stderr + receipt.read_text()
        )

    def test_explicit_rejected_tokens_do_not_leak_into_diagnostics(self) -> None:
        private, public, receipt = self.prepare()
        result = self.compare(
            private, public, receipt, "--reject-public-text", "reviewed"
        )
        self.assertNotEqual(result.returncode, 0)
        self.assertNotIn(
            "reviewed", result.stdout + result.stderr + receipt.read_text()
        )
        self.assertEqual(
            json.loads(receipt.read_text())["forbidden_public_text"],
            {"token_1": ["source.txt"]},
        )

    def test_shallow_history_is_rejected(self) -> None:
        private, _public, receipt = self.prepare()
        shallow = receipt.parent / "shallow"
        subprocess.run(
            ["git", "clone", "-q", "--depth", "1", private.as_uri(), str(shallow)],
            check=True,
        )
        self.assert_rejected(private, shallow, receipt, "complete repository history")


if __name__ == "__main__":
    unittest.main()
