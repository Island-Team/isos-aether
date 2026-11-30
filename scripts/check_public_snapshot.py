#!/usr/bin/env python3
"""Compare tracked source bytes and modes before an independent public snapshot PR."""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import stat
import subprocess
from pathlib import Path

from public_snapshot_policy import audit_public_tree, policy_excludes, write_report


def git(root: Path, *arguments: str) -> str:
    return subprocess.check_output(
        ["git", "--no-replace-objects", "-C", str(root), *arguments], text=True
    )


def repository_identity(root: Path) -> tuple[str | None, str, set[str]]:
    if Path(git(root, "rev-parse", "--show-toplevel").strip()).resolve() != root:
        raise ValueError(f"expected a repository root: {root}")
    if git(root, "rev-parse", "--is-shallow-repository").strip() == "true":
        raise ValueError(
            "complete repository history is required for snapshot comparison"
        )
    head_result = subprocess.run(
        ["git", "-C", str(root), "rev-parse", "--verify", "HEAD"],
        text=True,
        capture_output=True,
        check=False,
    )
    head = head_result.stdout.strip() if head_result.returncode == 0 else None
    tree = git(root, "write-tree").strip()
    return head, tree, set(git(root, "rev-list", "--all").splitlines())


def validate_public_symlinks(root: Path, manifest: dict[str, dict[str, str]]) -> None:
    """Resolve links using tracked entries only; never read an untracked link target."""
    directories = {""}
    for name in manifest:
        directories.update(
            str(parent) for parent in Path(name).parents if str(parent) != "."
        )
    graph: dict[str, list[str]] = {name: [] for name in directories | manifest.keys()}
    for name in (directories | manifest.keys()) - {""}:
        parent = str(Path(name).parent)
        graph["" if parent == "." else parent].append(name)
    for name, entry in manifest.items():
        if entry["mode"] != "120000":
            continue
        pending = list(Path(name).parts)
        resolved: list[str] = []
        traversals = 0
        while pending:
            component = pending.pop(0)
            if component in {"", "."}:
                continue
            if component == "..":
                if not resolved:
                    raise ValueError(f"public symlink escapes tracked tree: {name}")
                resolved.pop()
                continue
            candidate = "/".join([*resolved, component])
            target_entry = manifest.get(candidate)
            if target_entry and target_entry["mode"] == "120000":
                target = os.readlink(root / candidate)
                if os.path.isabs(target):
                    raise ValueError(f"absolute public symlink: {name}")
                traversals += 1
                if traversals > 40:
                    raise ValueError(f"public symlink cycle or excessive chain: {name}")
                pending = [*Path(target).parts, *pending]
                continue
            if candidate not in manifest and candidate not in directories:
                raise ValueError(
                    f"public symlink target is not tracked: {name} -> {candidate}"
                )
            if pending and candidate not in directories:
                raise ValueError(f"public symlink traverses a file: {name}")
            resolved.append(component)
        graph[name].append("/".join(resolved))

    # Directory links can create cycles even when each link resolves on its own.
    active: set[str] = set()
    completed: set[str] = set()

    def visit(name: str) -> None:
        if name in active:
            raise ValueError(f"public symlink directory cycle: {name}")
        if name in completed:
            return
        active.add(name)
        for child in graph[name]:
            visit(child)
        active.remove(name)
        completed.add(name)

    visit("")


def tracked_manifest(root: Path) -> dict[str, dict[str, str]]:
    untracked = subprocess.check_output(
        ["git", "-C", str(root), "ls-files", "--others", "--exclude-standard", "-z"]
    )
    if untracked:
        names = [os.fsdecode(name) for name in untracked.split(b"\0") if name]
        raise ValueError(
            f"stage or remove untracked files before comparison: {names[:10]}"
        )
    listing = subprocess.check_output(
        ["git", "-C", str(root), "ls-files", "--stage", "-z"]
    )
    object_format = git(root, "rev-parse", "--show-object-format").strip()
    result: dict[str, dict[str, str]] = {}
    for entry in listing.split(b"\0"):
        if not entry:
            continue
        header, path_bytes = entry.split(b"\t", 1)
        mode, object_id, stage = header.decode("ascii").split(" ")
        if stage != "0" or mode not in {"100644", "100755", "120000"}:
            raise ValueError(
                f"unsupported tracked entry: {os.fsdecode(path_bytes)} ({mode}, stage {stage})"
            )
        relative = os.fsdecode(path_bytes)
        path = root / relative
        if any(
            parent.is_symlink()
            for parent in path.parents
            if parent != root and root in parent.parents
        ):
            raise ValueError(f"tracked path traverses a symlink directory: {relative}")
        if mode == "120000":
            if not path.is_symlink():
                raise ValueError(f"tracked symlink changed type: {relative}")
            payload = os.fsencode(os.readlink(path))
        else:
            if not path.is_file() or path.is_symlink():
                raise ValueError(f"tracked file changed type: {relative}")
            actual_mode = "100755" if path.stat().st_mode & stat.S_IXUSR else "100644"
            if actual_mode != mode:
                raise ValueError(
                    f"tracked file mode differs from Git index: {relative}"
                )
            payload = path.read_bytes()
        staged_hash = hashlib.new(
            object_format, f"blob {len(payload)}\0".encode() + payload
        ).hexdigest()
        if staged_hash != object_id:
            raise ValueError(f"worktree bytes differ from staged index: {relative}")
        result[relative] = {"mode": mode, "sha256": hashlib.sha256(payload).hexdigest()}
    return dict(sorted(result.items()))


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("private", type=Path, help="reviewed private checkout")
    parser.add_argument(
        "public", type=Path, help="independent-history public snapshot checkout"
    )
    parser.add_argument(
        "--output",
        type=Path,
        required=True,
        help="JSON receipt outside both source trees",
    )
    parser.add_argument(
        "--exclude-private-prefix",
        action="append",
        default=[],
        help="reviewed private-only directory prefix, including trailing slash",
    )
    parser.add_argument(
        "--allow-changed",
        action="append",
        default=[],
        help="reviewed public-only overlay path; both byte digests enter receipt",
    )
    parser.add_argument(
        "--reject-public-text",
        action="append",
        default=[],
        help="literal token forbidden in public tracked paths and text",
    )
    args = parser.parse_args()
    private_root = args.private.resolve(strict=True)
    public_root = args.public.resolve(strict=True)
    if private_root.is_relative_to(public_root) or public_root.is_relative_to(
        private_root
    ):
        parser.error("private and public repositories must be distinct and nonnested")
    output = args.output.resolve()
    if output.is_relative_to(private_root) or output.is_relative_to(public_root):
        parser.error("receipt output must be outside both source trees")
    private_git = Path(
        git(
            private_root, "rev-parse", "--path-format=absolute", "--git-common-dir"
        ).strip()
    ).resolve()
    public_git = Path(
        git(
            public_root, "rev-parse", "--path-format=absolute", "--git-common-dir"
        ).strip()
    ).resolve()
    if private_git == public_git:
        parser.error("private and public must use separate Git repositories")
    source_commit, private_tree, private_history = repository_identity(private_root)
    public_commit, public_tree, public_history = repository_identity(public_root)
    if source_commit is None:
        parser.error("private source must have a reviewed HEAD commit")
    # Private remotes may include the independent public repository. Only the
    # reviewed private source ancestry is forbidden in public reachable history.
    private_history = set(git(private_root, "rev-list", source_commit).splitlines())
    if private_history & public_history:
        parser.error("private and public repositories share reachable commit history")
    if (
        source_commit
        and git(private_root, "rev-parse", f"{source_commit}^{{tree}}").strip()
        != private_tree
    ):
        parser.error("private reviewed HEAD must match its staged index")
    private = tracked_manifest(private_root)
    public = tracked_manifest(public_root)
    validate_public_symlinks(public_root, public)
    prefixes = tuple(args.exclude_private_prefix)
    if any(
        not prefix.endswith("/") or prefix.startswith("/") or ".." in Path(prefix).parts
        for prefix in prefixes
    ):
        parser.error("excluded prefixes must be relative directories ending in /")
    excluded = sorted(
        name for name in private if name.startswith(prefixes) or policy_excludes(name)
    )
    if prefixes and any(
        not any(name.startswith(prefix) for name in excluded) for prefix in prefixes
    ):
        parser.error(
            "each excluded prefix must select at least one private tracked path"
        )
    forbidden_paths = sorted(name for name in public if name.startswith(prefixes))
    expected = {name: data for name, data in private.items() if name not in excluded}
    missing = sorted(expected.keys() - public.keys())
    extra = sorted(public.keys() - expected.keys())
    changed = sorted(
        name
        for name in expected.keys() & public.keys()
        if expected[name] != public[name]
    )
    allowed = sorted(set(args.allow_changed))
    if any(name not in changed for name in allowed):
        parser.error("each allowed overlay must name an actual changed tracked path")
    disallowed = sorted(set(changed) - set(allowed))
    policy_errors = audit_public_tree(public_root)
    forbidden_text: dict[str, list[str]] = {}
    for token_index, token in enumerate(args.reject_public_text, start=1):
        encoded = token.encode("utf-8")
        matches = [
            name
            for name in public
            if encoded in os.fsencode(name)
            or encoded
            in (
                os.fsencode(os.readlink(public_root / name))
                if public[name]["mode"] == "120000"
                else (public_root / name).read_bytes()
            )
        ]
        if matches:
            forbidden_text[f"token_{token_index}"] = matches
    matched = not (
        missing
        or extra
        or disallowed
        or forbidden_paths
        or forbidden_text
        or policy_errors
    )
    receipt = {
        "source_commit": source_commit,
        "private_index_tree": private_tree,
        "public_commit": public_commit,
        "public_index_tree": public_tree,
        "private": private,
        "public": public,
        "excluded_private_paths": excluded,
        "allowed_public_overlays": allowed,
        "missing": missing,
        "extra": extra,
        "changed": changed,
        "disallowed_changed": disallowed,
        "forbidden_public_paths": forbidden_paths,
        "forbidden_public_text": forbidden_text,
        "public_policy_errors": policy_errors,
        "matched": matched,
    }
    write_report(output, receipt)
    print(
        json.dumps(
            {
                "matched": matched,
                "private_files": len(private),
                "public_files": len(public),
                "excluded_private_paths": excluded,
                "allowed_public_overlays": allowed,
                "missing": missing,
                "extra": extra,
                "disallowed_changed": disallowed,
                "forbidden_public_paths": forbidden_paths,
                "forbidden_public_text": forbidden_text,
                "public_policy_errors": policy_errors,
            },
            sort_keys=True,
        )
    )
    if not matched:
        raise SystemExit(1)


if __name__ == "__main__":
    main()
