"""Serve sealed release assets locally and record the replay before draft promotion."""

import json
import os
import pathlib
import shutil
import sys
import tempfile
from urllib.parse import urlsplit


def record_replay(pattern, name):
    layouts = [
        path
        for path in pathlib.Path(tempfile.gettempdir()).glob(pattern)
        if (path / "graph-0/managed-replay/stop.json").is_file()
        and (path / receipt_path).is_file()
    ]
    (layout,) = layouts
    evidence = state / name
    shutil.copytree(layout / "graph-0/managed-replay", evidence / "managed-replay")
    shutil.copy2(layout / receipt_path, evidence / "candidate-receipt.json")


remote = pathlib.Path(os.environ["TEST_RELEASE_ASSETS"])
state = pathlib.Path(os.environ["TEST_RELEASE_STATE"])
manifest = json.loads((remote / "release.json").read_text())
repo = manifest["source_url"].split("github.com/", 1)[1]
tag = f"v{manifest['version']}"
asset = manifest["assets"][0]
archive = asset.get("name") or pathlib.PurePosixPath(urlsplit(asset["url"]).path).name
asset_names = ["release.json", archive, "qualification.json"]
receipt_path = (
    pathlib.Path("data/state/packages")
    / manifest["id"]
    / manifest["version"]
    / "receipt.json"
)
trace_path = state / "github-events.jsonl"
trace = trace_path.read_text().splitlines() if trace_path.exists() else []
published = state / "published"
args = sys.argv[1:]
with (state / "github-attempts.jsonl").open("a") as log:
    log.write(json.dumps(args) + "\n")
if args[:2] not in (["release", "list"], ["api", f"repos/{repo}/git/ref/tags/{tag}"]):
    timeline = pathlib.Path(os.environ["TEST_RELEASE_CATALOG_EVENTS"]).read_bytes()
    current = timeline[int(os.environ["TEST_RELEASE_CATALOG_OFFSET"]) :]
    assert any(
        line.startswith(b"POST /api/packages/v2/submissions/preflight ready ")
        for line in current.splitlines()
    ), "GitHub release operation occurred before the authenticated Catalog preflight"
repo_args = ["--repo", repo]
tag_ref = ["api", f"repos/{repo}/git/ref/tags/{tag}"]
view = ["release", "view", tag, *repo_args, "--json", "isDraft,assets"]
expected = [
    ["release", "list", *repo_args, "--limit", "1000", "--json", "tagName,isDraft"],
    tag_ref,
    tag_ref,
    view,
    *[
        ["release", "download", tag, *repo_args, "--pattern", asset, "--dir"]
        for asset in asset_names
    ],
    view,
    *[
        ["release", "download", tag, *repo_args, "--pattern", asset, "--dir"]
        for asset in asset_names
    ],
    ["release", "download", tag, *repo_args, "--pattern", archive, "--dir"],
    ["release", "edit", tag, *repo_args, "--draft=false"],
    view,
][len(trace)]
download = expected[:2] == ["release", "download"]
assert (args[:-1] if download else args) == expected, args
with trace_path.open("a") as log:
    log.write(json.dumps(expected) + "\n")

match args[:2]:
    case ["release", "list"]:
        record_replay("isos-release-recheck-*", "preflight")
        major, minor, patch = manifest["version"].split(".")
        print(
            json.dumps(
                [{"tagName": f"v{major}.{minor}.{int(patch) - 1}", "isDraft": False}]
            )
        )
    case ["api", _]:
        print(
            json.dumps({"object": {"type": "commit", "sha": manifest["source_commit"]}})
        )
    case ["release", "view"]:
        print(
            json.dumps(
                {
                    "isDraft": not published.is_file(),
                    "assets": [{"name": asset} for asset in asset_names],
                }
            )
        )
    case ["release", "download"]:
        source = remote / expected[-2]
        destination = pathlib.Path(args[-1]) / source.name
        shutil.copyfile(source, destination)
        if len(trace) == 11 and os.environ["TEST_RELEASE_CORRUPT_FINAL_ARCHIVE"] == "1":
            with destination.open("r+b") as payload:
                first = payload.read(1)
                assert first
                payload.seek(0)
                payload.write(bytes([first[0] ^ 1]))
    case ["release", "edit"]:
        assert os.environ["TEST_RELEASE_CORRUPT_FINAL_ARCHIVE"] == "0"
        record_replay(".tmp*", "downloaded")
        published.write_text(f"{tag}\n")
    case _:
        raise AssertionError(args)
