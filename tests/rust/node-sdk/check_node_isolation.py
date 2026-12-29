"""Compile the remaining built-ins after withdrawing each node from a disposable workspace."""

import os
import shutil
import subprocess
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
# Entry points recognized by each owner's build-time discovery.
FACTORIES = {
    "eos-builtin-nodes": ("pub fn compiled()", "pub fn declaration()"),
    "isos-builtin-nodes": ("pub fn compiled()",),
}


def check(workspace: Path) -> None:
    crates = workspace / "crates"
    crates.mkdir()
    for name in ("contract", "tests", "Cargo.toml", "Cargo.lock"):
        (workspace / name).symlink_to(ROOT / name)
    for crate in (ROOT / "crates").iterdir():
        if crate.name in FACTORIES:
            shutil.copytree(crate, crates / crate.name)
        else:
            (crates / crate.name).symlink_to(crate)

    target_dir = Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target")).resolve()
    for owner, factories in FACTORIES.items():
        for node in sorted((crates / owner).glob("*/*/*.rs")):
            if node.stem == node.parent.name:
                continue
            source = node.read_text()
            if not any(factory in source for factory in factories):
                continue
            print(
                f"Compiling {owner} without {node.relative_to(crates / owner)}",
                flush=True,
            )
            hidden = node.rename(workspace / "withdrawn.rs")
            implementation = node.with_suffix("")
            if implementation.is_dir():
                implementation.rename(workspace / "withdrawn")
            subprocess.run(
                [
                    "cargo",
                    "check",
                    "--locked",
                    "--offline",
                    "--quiet",
                    "--lib",
                    "-p",
                    owner,
                ],
                cwd=workspace,
                env={**os.environ, "CARGO_TARGET_DIR": str(target_dir)},
                check=True,
            )
            hidden.rename(node)
            if (workspace / "withdrawn").is_dir():
                (workspace / "withdrawn").rename(implementation)


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as directory:
        check(Path(directory))
