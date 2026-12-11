"""Build the native foundation as part of packaging, never during runtime import."""

from __future__ import annotations

import os
import shutil
import subprocess
import tempfile
from pathlib import Path

from setuptools import setup
from setuptools.command.build_py import build_py
from wheel.bdist_wheel import bdist_wheel


class BuildNative(build_py):
  def run(self) -> None:
    super().run()
    crate = Path(__file__).resolve().parent
    repository = crate.parents[1]
    target = Path(os.environ.get("CARGO_TARGET_DIR", repository / "target"))
    if not target.is_absolute():
      target = repository / target
    subprocess.run(
      [
        "cargo",
        "build",
        "--locked",
        "--release",
        "-p",
        "island-foundation",
        "-p",
        "island-node-sdk",
        "--manifest-path",
        str(repository / "Cargo.toml"),
      ],
      check=True,
      cwd=repository,
    )
    for artifact, installed_name in (
      ("libisland_foundation.so", "libisos_foundation.so"),
      ("libisland_node_sdk.so", "libisland_node_sdk.so"),
    ):
      native = target / "release" / artifact
      if not native.is_file():
        raise RuntimeError(f"native build did not produce {native}")
      roots = [Path(self.build_lib)]
      if getattr(self, "editable_mode", False):
        roots.append(crate / "python")
      for root in roots:
        destination = root / "isos_foundation/_native" / installed_name
        destination.parent.mkdir(parents=True, exist_ok=True)
        with tempfile.NamedTemporaryFile(
          dir=destination.parent, delete=False
        ) as staged:
          temporary = Path(staged.name)
        try:
          shutil.copy2(native, temporary)
          os.replace(temporary, destination)
        finally:
          temporary.unlink(missing_ok=True)


class BinaryWheel(bdist_wheel):
  def finalize_options(self) -> None:
    super().finalize_options()
    self.root_is_pure = False

  def get_tag(self) -> tuple[str, str, str]:
    return "py3", "none", super().get_tag()[2]


setup(cmdclass={"build_py": BuildNative, "bdist_wheel": BinaryWheel})
