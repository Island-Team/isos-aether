"""Assemble the base checker runtime using the explicitly selected CPython."""

import importlib.util
import os
import re
import shutil
import subprocess
import sys
import sysconfig
from pathlib import Path
from zipfile import ZIP_STORED, ZipFile, ZipInfo


def copy_linked_libraries(interpreter: Path, library: Path) -> Path:
    """Copy exactly the interpreter's resolved glibc loader and shared libraries."""
    dependencies = subprocess.run(
        ["ldd", str(interpreter)], check=True, capture_output=True, text=True
    ).stdout
    loader = library / "loader.so"
    seen = {loader.name, f"python3{sys.version_info.minor}.zip"}
    for line in dependencies.splitlines():
        line = line.strip()
        if re.fullmatch(r"linux-(vdso|gate)\.so(?:\.\d+)? \(0x[\da-fA-F]+\)", line):
            continue
        dependency = re.fullmatch(r"([\w.+-]+) => (/.+) \(0x[\da-fA-F]+\)", line)
        if dependency is not None:
            name, source = dependency.groups()
            if name in seen:
                raise ValueError(f"duplicate interpreter dependency {name}")
            seen.add(name)
            shutil.copyfile(source, library / name)
            continue
        loader_path = re.fullmatch(r"(/.+/ld-linux[^/]*) \(0x[\da-fA-F]+\)", line)
        if loader_path is None or loader.exists():
            raise ValueError(f"unsupported CPython dependency: {line}")
        shutil.copyfile(loader_path[1], loader)
        loader.chmod(0o700)
    if not loader.is_file() or "libc.so.6" not in seen:
        raise ValueError("CPython must use a dynamically linked glibc runtime")
    return loader


def archive_standard_library(destination: Path) -> None:
    stdlib = Path(sysconfig.get_path("stdlib"))
    excluded = {"site-packages", "dist-packages", "test", "tests", "__pycache__"}
    with ZipFile(destination, "x", compression=ZIP_STORED) as archive:
        for path in sorted(stdlib.rglob("*.py")):
            relative = path.relative_to(stdlib)
            if excluded.isdisjoint(relative.parts):
                archive.writestr(ZipInfo(relative.as_posix()), path.read_bytes())


def prepare(root: Path) -> None:
    if (
        sys.platform != "linux"
        or sys.implementation.name != "cpython"
        or not (3, 10) <= sys.version_info[:2] <= (3, 14)
    ):
        raise ValueError("checker preparation requires Linux CPython 3.10–3.14")
    interpreter = Path(sys.executable).resolve(strict=True)
    binary = root / f"bin/python3.{sys.version_info.minor}"
    library = root / "lib"
    binary.parent.mkdir(parents=True)
    library.mkdir()
    shutil.copyfile(interpreter, binary)
    binary.chmod(0o700)
    loader = copy_linked_libraries(interpreter, library)
    if sys.version_info >= (3, 13):
        # dataclasses imports inspect/dis; CPython 3.13's dis requires native _opcode.
        opcode = importlib.util.find_spec("_opcode")
        if opcode and opcode.origin not in {None, "built-in"}:
            source = Path(opcode.origin)
            extensions = library / f"python3.{sys.version_info.minor}" / "lib-dynload"
            extensions.mkdir(parents=True)
            shutil.copyfile(source, extensions / source.name)
    archive_standard_library(library / f"python3{sys.version_info.minor}.zip")
    # Use the staged loader and library, with the same Python flags as Check.
    subprocess.run(
        [
            str(loader),
            "--library-path",
            str(library),
            str(binary),
            *(["-P"] if sys.version_info >= (3, 11) else []),
            "-s",
            "-S",
            "-B",
            "-X",
            "utf8",
            "-c",
            "import dataclasses, encodings, json, sys, typing; assert sys.prefix == sys.argv[1]",
            str(root),
        ],
        env={"PYTHONHOME": os.fspath(root), "LC_ALL": "C"},
        check=True,
    )


if __name__ == "__main__":
    try:
        prepare(Path(sys.argv[1]))
    except (OSError, ValueError, subprocess.CalledProcessError) as error:
        raise SystemExit(f"prepare checker runtime: {error}") from None
