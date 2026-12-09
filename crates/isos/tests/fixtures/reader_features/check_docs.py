#!/usr/bin/env python3
"""Check P05 bilingual links and shared contract identifiers."""

import re
from pathlib import Path


ROOT = Path(__file__).resolve().parents[5]
PACKAGE_CONTRACT_PAIRS = [
    ("docs/api/package.md", "docs_cn/api/package_cn.md"),
    ("docs/api/server/package-admission.md", "docs_cn/api/server/package-admission_cn.md"),
    *[
        (f"docs/api/package/{module}.md", f"docs_cn/api/package/{module}_cn.md")
        for module in (
            "manifest", "configuration", "contributions",
            "qualification", "scaffolds", "bindings", "native-example",
        )
    ],
]
PAIRS = [
    *PACKAGE_CONTRACT_PAIRS,
    ("docs/api/node.md", "docs_cn/api/node_cn.md"),
    ("docs/api/server/isos.md", "docs_cn/api/server/isos_cn.md"),
    ("docs/specs/core/isos/deployment.md", "docs_cn/specs/core/isos/deployment_cn.md"),
    ("docs/start.md", "docs_cn/start_cn.md"),
    ("crates/isos/tests/fixtures/reader_features/README.md", "crates/isos/tests/fixtures/reader_features/README_cn.md"),
]
SHARED = [
    "supported_graph_versions", "supported_node_type_versions", "supported_node_types",
    "package-process-v1", "reader_identity_invalid", "reader_graph_unsupported",
    "reader_type_unsupported", "reader_feature_unsupported", "reader_binary_mismatch",
    "reader_package_pin_mismatch",
    "managed-config-v1", "eos-gateway-client-v2", "uv sync", "/settings/role",
]


def main() -> None:
    for en, cn in PAIRS:
        for name in (en, cn):
            path = ROOT / name
            text = path.read_text()
            for target in re.findall(r"\[[^]]+\]\(([^)]+)\)", text):
                if target.startswith(("http://", "https://", "/")):
                    continue
                destination = path.parent / target.split("#", 1)[0]
                assert destination.exists(), (name, target)
    en, cn = (
        "\n".join((ROOT / pair[language]).read_text() for pair in PACKAGE_CONTRACT_PAIRS)
        for language in range(2)
    )
    for token in SHARED:
        assert token in en and token in cn, token
    print("P05 bilingual links and shared identifiers valid")


if __name__ == "__main__":
    main()
