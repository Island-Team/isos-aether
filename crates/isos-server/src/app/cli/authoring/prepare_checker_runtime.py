"""Assemble the base checker runtime using the explicitly selected CPython."""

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
    seen = {loader.name, "python312.zip"}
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
        or sys.version_info[:2] != (3, 12)
    ):
        raise ValueError("checker preparation requires Linux CPython 3.12")
    interpreter = Path(sys.executable).resolve(strict=True)
    binary = root / "bin/python3.12"
    library = root / "lib"
    binary.parent.mkdir(parents=True)
    library.mkdir()
    shutil.copyfile(interpreter, binary)
    binary.chmod(0o700)
    loader = copy_linked_libraries(interpreter, library)
    archive_standard_library(library / "python312.zip")
    # Use the staged loader and library, with the same Python flags as Check.
    subprocess.run(
        [
            str(loader),
            "--library-path",
            str(library),
            str(binary),
            "-P",
            "-s",
            "-S",
            "-B",
            "-X",
            "utf8",
            "-c",
            "import encodings, json, sys; assert sys.prefix == sys.argv[1]",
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
