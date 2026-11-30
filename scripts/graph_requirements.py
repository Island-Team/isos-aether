"""Generate portable requirements for flat saved graphs without local installs."""

from typing import Any


def refresh_requirements(graph: dict[str, Any]) -> None:
    packages: dict[str, str] = {}
    for node in graph["nodes"].values():
        settings = node.get("settings", {})
        pins = [node.get("package"), node.get("adapter", {}).get("package")]
        pins.extend(
            entry.get("package") for entry in settings.get("skill_executables", [])
        )
        if settings.get("package") is not None:
            pins.append({"id": settings["package"], "version": settings.get("version")})
        for pin in pins:
            if pin is None:
                continue
            package_id, version = pin["id"], pin["version"]
            if not isinstance(package_id, str) or not isinstance(version, str):
                raise TypeError("incomplete package pin")
            if package_id in packages and packages[package_id] != version:
                raise ValueError(f"conflicting package versions for {package_id}")
            packages[package_id] = version
    requirements = graph.setdefault(
        "requirements",
        {"isos_min_inclusive": "0.2.3", "isos_max_exclusive": "0.2.4"},
    )
    requirements["packages"] = dict(sorted(packages.items()))
