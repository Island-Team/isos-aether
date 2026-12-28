# EOS Vision provenance Q01 cases

[中文][doc:tests.fixtures.q01-vision-provenance:zh] | [Contributing][doc:contributing] > EOS Vision provenance Q01 cases

These frozen design cases describe the expected provenance of observations on the EOS Vision route. They require a live replay for runtime evidence. `cases.json` fixes positive and negative owner expectations for the first implementation tests. Run `python3 tests/fixtures/q01_vision_provenance/check_cases.py` to validate case structure. The selected Q01 replay must later exercise the live route, identity, cap and queue counters; this fixture alone does not close Q01.

<!-- doc-links:start -->
[doc:contributing]: <../../../docs/contributing.mdx>
[doc:tests.fixtures.q01-vision-provenance:zh]: <README_cn.md>
<!-- doc-links:end -->
