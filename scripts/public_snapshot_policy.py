#!/usr/bin/env python3
"""Audit tracked public-snapshot files without displaying their contents."""

from __future__ import annotations

import argparse
import fnmatch
import json
import os
import re
import subprocess
import tempfile
from pathlib import Path, PurePosixPath
from urllib.parse import unquote

import tomllib

_ROADMAP_NAMES = {"roadmap.md", "roadmap_cn.md", "roadmap.mdx", "roadmap_cn.mdx"}

# These are private deployment/integration paths, not generic SDK interfaces.
_PRIVATE_PATTERNS = (
    "release.md",
    "release_cn.md",
    "type.md",
    "etc/eos/eos.toml",
    "etc/eos/eos.example.toml",
    "etc/ext/live/binding.toml",
    "etc/eos/backends/charlie.toml",
    "scripts/ros2_adapter/*",
    "share/eos/skills/native/*",
    "share/eos/workflows/*.json",
    "adapters/eos-cxx/runtime/skills/builtin/tests/primitive_lifecycle_test.cpp",
    "adapters/eos-cxx/runtime/skills/builtin/tests/registry_test.cpp",
    "adapters/eos-cxx/runtime/northbound/workflow/tests/registry_test.cpp",
    "scripts/alsa_device.py",
    "scripts/speaker.sh",
    "scripts/speaker_test.sh",
    "scripts/sys_dev.py",
    "scripts/sys_dev.sh",
    "scripts/kill-all.sh",
    "etc/systemd/user/island-audio-defaults.service",
    "etc/systemd/system/*.service",
    "tests/eos/test_alsa_device_script.py",
    "tests/eos/test_sys_dev_script.py",
    "tests/eos/test_kill_all.sh",
    "ei/etc/ei/profiles/live.toml",
    "ei/etc/ei/profiles/fleet.toml",
    "ei/etc/ei/custom/*",
    "config/deployments/*",
    "config/isos/launch.toml",
    "config/isos/install.toml",
    "config/isosui.toml",
    "config/isos/custom/*",
    "config/custom/*",
    "config/ei/custom/*",
    "config/ei/prompt.md",
    "config/.graph-migration.lock",
    "config/.graph-binding-recovery.lock",
    "ei/captures/*",
    "ei/report.md",
)
_LITERAL_EXEMPTIONS = {
    "scripts/public_snapshot_policy.py",
    "tests/test_public_snapshot_policy.py",
}
_PRIVATE_REPOSITORY = "Island-Team/" + "isos-" + "p"
_ALLOWED_REPOSITORIES = {"isos-aether", "isos-mujoco-sim"}
_REPOSITORY_URL = re.compile(
    r"(?:https?://|git@)?(?:www\.)?github\.com[/:]Island-Team/([A-Za-z0-9_.-]+)",
    re.IGNORECASE,
)
_MARKDOWN_LINK = re.compile(
    r"\]\(\s*<?([^\s)>]+)|^\s*\[[^\]\n]+\]:\s*<?([^\s>]+)"
    r"|<(https?://[^<>\s]+)>|\bhref=[\"']([^\"']+)[\"']",
    re.MULTILINE,
)
_TARGET_NOTE = re.compile(
    r"^\s*\*\*(?:Target\s+design\s*[—–-]+\s*not\s+implemented"
    r"|目标设计[\s—–:：,，-]*(?:尚未|未)(?:完整)?实现)",
    re.IGNORECASE,
)


def policy_excludes(relative: str) -> bool:
    """Return whether a repository-relative POSIX path is private release input."""
    path = PurePosixPath(relative)
    parts = path.parts
    if path.is_absolute() or ".." in parts or not parts:
        return True
    name = path.name.lower()
    # Deployment overlays never become public source; annotated examples and
    # the shared resource declaration retain their independent owning roles.
    if path.suffix == ".toml" and not path.name.endswith(".example.toml"):
        if path.parent == PurePosixPath("config/isos"):
            return True
        if path.parent == PurePosixPath("config/ei"):
            return True
        if path.parent == PurePosixPath("config/ei/profiles"):
            return True
    # The unified development graph pool contains reviewed graphs, layouts and its guide.
    if path.parent == PurePosixPath("data/graph-pool") and (
        name in {"readme.md", "readme_cn.md"}
        or re.fullmatch(r"[a-z0-9_-]{1,48}\.nodes\.json", name)
        or re.fullmatch(r"web-ui-[a-z0-9_-]{1,48}\.json", name)
    ):
        return False
    if any(
        part in {"data", ".venv", ".worktrees", ".zcode", ".vscode"} for part in parts
    ):
        return True
    if name in {
        *_ROADMAP_NAMES,
        "auth.json",
        "package-sources.json",
        "secrets.toml",
    }:
        return True
    if name == ".env" or (name.startswith(".env.") and name != ".env.example"):
        return True
    if name.endswith((".pem", ".key", ".private.cpp")):
        return True
    return any(
        fnmatch.fnmatchcase(path.as_posix(), pattern)
        or (pattern.endswith("/*") and path.as_posix() == pattern[:-2])
        for pattern in _PRIVATE_PATTERNS
    )


def _roadmap_target(target: str) -> bool:
    path = re.split(r"[?#]", unquote(target), maxsplit=1)[0]
    return PurePosixPath(path).name.lower() in _ROADMAP_NAMES


def _registry_error(text: str) -> str | None:
    try:
        registry = tomllib.loads(text)
    except tomllib.TOMLDecodeError:
        return "invalid_topic_registry_toml"
    if type(registry.get("version")) is not int or registry["version"] != 1:
        return "invalid_topic_registry_type"
    pages = registry.get("pages")
    topics = registry.get("topics", {})
    if not isinstance(pages, dict) or not isinstance(topics, dict):
        return "invalid_topic_registry_type"
    for page in pages.values():
        if not isinstance(page, dict) or any(
            not isinstance(page.get(language), str) for language in ("en", "zh")
        ):
            return "invalid_topic_registry_type"
        if "parent" in page and not isinstance(page["parent"], str):
            return "invalid_topic_registry_type"
    for topic in topics.values():
        if not isinstance(topic, dict) or any(
            not isinstance(topic.get(field), str) for field in ("page", "anchor")
        ):
            return "invalid_topic_registry_type"
    if any(
        _roadmap_target(page[language])
        for page in pages.values()
        for language in ("en", "zh")
    ):
        return "roadmap_registry_destination"
    return None


def _roadmap_link(text: str) -> bool:
    for match in _MARKDOWN_LINK.finditer(text):
        target = unquote(next(value for value in match.groups() if value))
        if _roadmap_target(target):
            return True
    return False


def _authored_lines(text: str) -> list[str]:
    """Exclude fenced examples so a quoted convention is not a design paragraph."""
    result = []
    fence_character = ""
    fence_length = 0
    for line in text.splitlines():
        fence = re.match(r"^\s{0,3}(`{3,}|~{3,})", line)
        if fence:
            marker = fence.group(1)
            if not fence_character:
                fence_character, fence_length = marker[0], len(marker)
            elif marker[0] == fence_character and len(marker) >= fence_length:
                fence_character = ""
            continue
        if not fence_character:
            result.append(line)
    return result


def audit_public_tree(root: Path) -> list[str]:
    """Audit worktree bytes for Git-tracked paths only; errors contain no file text."""
    root = root.resolve()
    listing = subprocess.run(
        ["git", "-C", str(root), "ls-files", "--stage", "-z"],
        capture_output=True,
        check=False,
    )
    if listing.returncode:
        return [".: git_inventory_failed"]
    errors: set[str] = set()
    for entry in listing.stdout.split(b"\0"):
        if not entry:
            continue
        header, encoded_path = entry.split(b"\t", 1)
        mode, _, stage = header.decode("ascii").split()
        relative = os.fsdecode(encoded_path)
        label = json.dumps(relative, ensure_ascii=True)
        if stage != "0" or mode not in {"100644", "100755", "120000"}:
            errors.add(f"{label}: unsupported_git_entry")
            continue
        if policy_excludes(relative):
            errors.add(f"{label}: excluded_path")
            continue
        path = root / relative
        try:
            if any(
                parent.is_symlink()
                for parent in path.parents
                if parent != root and root in parent.parents
            ):
                raise OSError("parent type changed")
            if mode == "120000":
                if not path.is_symlink():
                    raise OSError("type changed")
                payload = os.fsencode(os.readlink(path))
            else:
                # Never follow a symlink substituted for a tracked regular file.
                if path.is_symlink() or not path.is_file():
                    raise OSError("type changed")
                payload = path.read_bytes()
        except OSError:
            errors.add(f"{label}: unreadable_tracked_path")
            continue
        try:
            text = payload.decode("utf-8")
        except UnicodeDecodeError:
            if relative == "docs/topics.toml":
                errors.add(f"{label}: invalid_topic_registry_toml")
            continue
        if relative == "docs/topics.toml":
            registry_error = _registry_error(text)
            if registry_error:
                errors.add(f"{label}: {registry_error}")
        if "\0" in text:
            continue
        if (
            relative not in _LITERAL_EXEMPTIONS
            and _PRIVATE_REPOSITORY.lower() in text.lower()
        ):
            errors.add(f"{label}: private_repository_literal")
        if path.suffix.lower() not in {".md", ".mdx"}:
            continue
        if _roadmap_link(text):
            errors.add(f"{label}: roadmap_link")
        if any(
            match.group(1).lower().removesuffix(".git") not in _ALLOWED_REPOSITORIES
            for match in _REPOSITORY_URL.finditer(text)
        ):
            errors.add(f"{label}: external_team_repository")
        if any(_TARGET_NOTE.match(line) for line in _authored_lines(text)):
            errors.add(f"{label}: private_target_design")
    return sorted(errors)


def write_report(output: Path, report: dict) -> None:
    """Atomically replace a report without modifying an existing shared inode."""
    output = output.resolve()
    output.parent.mkdir(parents=True, exist_ok=True)
    descriptor, temporary_name = tempfile.mkstemp(
        prefix=".public-report-", dir=output.parent
    )
    temporary = Path(temporary_name)
    try:
        with os.fdopen(descriptor, "w", encoding="utf-8") as stream:
            json.dump(report, stream, indent=2, sort_keys=True)
            stream.write("\n")
            stream.flush()
            os.fsync(stream.fileno())
        os.replace(temporary, output)
    finally:
        temporary.unlink(missing_ok=True)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path, nargs="?", default=Path.cwd())
    parser.add_argument(
        "--output", type=Path, help="Save a JSON report outside the audited root"
    )
    args = parser.parse_args()
    root = args.root.resolve()
    output = args.output.resolve() if args.output else None
    if output is not None and (output == root or root in output.parents):
        parser.error("--output must be outside the audited root")
    errors = audit_public_tree(root)
    report = {"passed": not errors, "errors": errors}
    if output is not None:
        write_report(output, report)
    print(json.dumps(report, sort_keys=True))
    raise SystemExit(bool(errors))


if __name__ == "__main__":
    main()
