# IsOS 统一发布

[English][doc:release:en] | [系统架构][doc:system.overview] > IsOS 统一发布

IsOS 交付一个带版本的产品发行包。通过资格验证的发行包包含管理器、EOS 程序及其调用的适配器、EI 程序及其依赖，以及 Web 和终端客户端。发布流程将 EI 和 EOS 作为发行包的组成部分进行验证。源码版本、图格式、HTTP 模式、protobuf 服务、节点类型 ID 和外部软件包身份各自独立版本化。发布和精确锁定外部软件包时，遵循[软件包发行契约][doc:sdk.package.package-release-contract]。

## 平台与 Python 支持

系统构建配置将产品绑定到一个 CPython 次版本、解释器可执行文件、Ubuntu 发行版与 CPU 架构。

| 系统 | CPython | CPU 架构 | 分发方式 |
| --- | --- | --- | --- |
| Ubuntu 22.04、24.04、26.04 LTS | 3.10、3.11、3.12、3.13、3.14 | x86_64、aarch64 | 30 个发行资格验证作业 |
| Ubuntu 22.10、23.04、23.10、24.10、25.04、25.10、26.10 | 3.10–3.14 | x86_64、aarch64 | 源码构建配置，需本地验证 |
| macOS | 预留 | 预留 | 占位配置，暂不提供构建与运行 |

只有对应作业在精确源码提交上通过后，该组合才取得资格。源码构建需要已选解释器、工具链与系统库。Mission 和软件包 Check 要求由 root 管理、无 setuid 位且支持 `--disable-userns` 的 Bubblewrap；Ubuntu 22.04 原有软件包需要升级。

产品归档包含对应 Python ABI 的原生依赖。安装器将主机配置记录到 `current/SYSTEM-PLATFORM.json`，源码构建使用 `data/isos/system-platform.json`。`isos doctor` 显示该配置。参见[安装指南][doc:isos.production]和[软件包发行契约][doc:sdk.package.package-release-contract]。

## 准备候选版本

从选择候选版本到发布与安装，资格验证始终对应同一个精确提交。

1. 选择准确的候选提交。
2. [在平台矩阵上验证候选版本](#qualify-candidate)。
3. [发布带标签的产品](#publish-tagged-product)。
4. [安装并验证已发布包](#doc-release-install-and-verify-a-published-bundle)。

从公开仓库中经审查的提交开始。记录完整提交 SHA、工具链版本、契约版本、支持平台和预定标签。检查受跟踪的文件和归档，确认包含安装和运行该提交所需的代码、文档和可移植配置。发布前对已暂存的公开文件运行 `python3 scripts/public_snapshot_policy.py .`，审查可达历史并检查导出的归档。

打标签前，运行根目录 Rust 格式检查、严格工作区 Clippy、串行工作区测试、锁定依赖的二进制构建、适用的 CMake/CTest 适配器检查、EI Ruff、Pyright、导入规则、模式检查及完整测试、UI 类型检查／测试／构建，以及双语文档检查。检查 EI wheel，确认不包含测试和私有文件。验证浏览器 Origin 准入仍限制于配置的公开客户端，缺少 EI 配置根目录时明确失败。用精确选定的线协议和生成绑定验证真实 EOS–EI 边界：发现、准入、重复操作 ID、终止确认、超时、取消、技能发现、资源流和不确定的 Stop。对干净安装的候选版本执行 IsOS 软件包验证、Apply、Run、Restart、Stop 和 `isos doctor`。将完整输出和工具版本保存在被忽略的 `data/test/<run-id>/`，并在发布凭据中列明未运行门禁或已知失败。

干净公开源码目录的核心门禁如下：

```sh
# 从仓库根目录运行；替换为空间充足的绝对输出路径。
BUILD_DIR="$PWD/data/build/release"
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --all-targets -- --test-threads=1
cargo build --locked --workspace --bins
cmake -S . -B "$BUILD_DIR" -DISLAND_BUILD_TESTS=ON
cmake --build "$BUILD_DIR"
ctest --test-dir "$BUILD_DIR" --output-on-failure
python3 scripts/check_doc_links.py --all
python3 crates/isos-server/tools/check_isos_docs.py
```

源码所在文件系统空间不足时，将 `BUILD_DIR`、`TMPDIR` 和 `CARGO_TARGET_DIR` 设为合适的绝对路径。候选版本凭据还应包含各归属方测试命令及适用的硬件或模拟器回放；候选验证成功不等于已发布标签验证通过。

启用 `ISLAND_BUILD_TESTS=ON` 后，根目录 CTest 会运行 `aether-runtime` 的 Rust 测试，作为 EOS 运行时检查。它不能替代上述完整工作区测试或受管理部署回放。

将候选归档安装到新的前缀后，使用一次性模拟部署验证随包启动器。测试运行 `isos doctor`，启动已安装的 EI 和 EOS 归属方，执行 Check、Apply 和 Run，并要求 Stop 得到确认。测试使用环回端点、全新的 IsOS 数据目录，以及包内默认配置和归属方路径。模拟器和硬件结果需分别保存在候选版本的证据中。

```sh
python3 tests/rust/isos/mock_product_lifecycle.py \
  --product-prefix /absolute/candidate-prefix --evidence data/test/candidate-mock
```

## 构建并发布统一产品

发布要求认证软件包发布预检的产品包前，请先部署 Package Center 对应接口。通过该接口完成首个检查发布的验证后，再宣布联机发布流程可用。参见[软件包操作][doc:packages.qualification-and-publication]。

<a id="qualify-candidate"></a>

### 在 GitHub Actions 上验证候选版本

使用已注册的 [Release IsOS 工作流](../.github/workflows/release-isos.yml)，在原生 Linux x86_64 和 aarch64 运行器上执行相同的资格检查。选择公开仓库中指向准确候选提交并包含候选模式工作流的分支。若默认分支的 Actions 表单仍只显示标签输入，请通过 GitHub CLI 显式指定候选分支。

在精确候选提交的检出目录中运行。将 `CANDIDATE_REF` 设为 GitHub 上的分支名，并将标签输入留空。

```sh
REPOSITORY=OWNER/REPOSITORY
CANDIDATE_REF=BRANCH
SOURCE_SHA="$(git rev-parse --verify HEAD)"
gh workflow run release-isos.yml --repo "$REPOSITORY" --ref "$CANDIDATE_REF" \
  --raw-field mode=candidate --raw-field "source_sha=$SOURCE_SHA"
```

若完整 SHA 与所选分支触发运行时的提交不一致，工作流会拒绝。全部 30 个矩阵作业检出该提交，构建对应的包，并将包重新安装到全新前缀。候选模式上传 Actions 产物，跳过发布作业。审查前生成的证据只适用于该精确提交，仍须进行独立审查，并对最终带标签的提交执行发布门禁。

从本次运行的 Actions URL 取得 `RUN_ID`。核对运行的 `headSha` 与 `SOURCE_SHA`，确认全部 30 个矩阵作业均已通过，并在产物过期前下载。

```sh
RUN_ID=RUN_ID_FROM_ACTIONS_URL
gh run view "$RUN_ID" --repo "$REPOSITORY" --json headSha,conclusion,jobs,url
gh run download "$RUN_ID" --repo "$REPOSITORY" --dir "data/test/$RUN_ID" \
  --pattern 'isos-*' --pattern 'qualification-*'
for bundle in "data/test/$RUN_ID"/isos-*; do
  (cd "$bundle" && sha256sum -c -- *.sha256) || exit 1
done
```

每个 `isos-ARCH-ubuntu-VERSION-python-MINOR` 产物包含对应安装包及校验和；Ubuntu 24.04 / Python 3.12 作业保留名称 `isos-x86_64` 与 `isos-aarch64`。在对应的 `qualification-*` 产物中核对 `installed-release.json` 的 SHA、架构、Ubuntu 发行版及 Python 次版本。保留 `commands.log`、记录的校验和及 `network.json`。安装态测试屏蔽源码检出目录，并在仅启用环回接口的网络命名空间中运行。测试失败也会尝试上传证据。工作流产物保留七天。

- **Mock 资格验证夹具。** 检查 `doctor.json`、`arm-observation.json` 中记录的机械臂观测，以及 Check、Apply 和 Run 命令记录。对照 `running.json` 和 `owner-run.json` 的修订及运行 ID，再核对 `stop.json` 中确认的 Stop 是否属于同一运行。
- **外部 EI 软件包。** 将 `external-package/external-checker-kit.json` 与任务的 `checker-kit.sha256` 对照，验证该平台的验证套件已离线导入。在 `external-package/` 内，将 `external-install-plan.json` 和 `external-package.json` 中经验证的回执与 `owner-run.json` 的运行清单对照。在 `external-checker-*.json` 中检查草稿及图选择结果。工作进程与探测记录显示随包提供的 EI 进程、类型化输出，以及对无效请求和旧修订请求的拒绝。在 `stop.json` 中核对同一运行的 Stop 确认，再在 `external-stopped-processes.json` 和 `external-probe-after-stop.json` 中检查工作进程退出与请求隔离。

### 捕获检查器套件候选产物

若要审查检查器套件，在触发候选工作流时添加 `--raw-field checker_kit_assets=true`。两种架构上的 Ubuntu 24.04 / CPython 3.12 作业记录提供运行时文件及标准库 ZIP 成员的 Ubuntu 软件包，并在隔离的 APT 目录中从 Ubuntu 签名源码索引下载精确对应的源码软件包版本。版本缺失、运行时字节无归属或校验和不符都会使捕获失败。

只读验证作业通过后，下载 `verified-checker-kits`。该作业将 `checker-kit-x86_64` 和 `checker-kit-aarch64` 中的两个运行时归档及各自的源码归档与对应产品和安装态资格验证对照。将 `external-package/external-checker-kit.json` 中的套件摘要与 `*-provenance.json` 中的运行时归档对照，并将该清单的提交与架构同 `installed-release.json` 对照。独立源码归档包含运行时清单、许可声明及精确的 Ubuntu 源码描述符和对应文件。审查时将两个归档、相邻校验和及来源清单一并保留。

在 Ubuntu Noble 上捕获本地候选产物时，先用已安装的管理器准备运行时，再运行 `bash scripts/capture_checker_kit.sh /usr/bin/python3.12 RUNTIME INSTALLED_RELEASE_JSON FRESH_OUTPUT`。三个 `tests/test_*checker_kit*.py` 模块验证清单和源码不符时的拒绝行为、归档完整性，以及文件权限变化时的可复现性。

<a id="publish-tagged-product"></a>

### 发布带标签的产品

在 `release` 模式下提供已有的 `vMAJOR.MINOR.PATCH` 标签，并将 `source_sha` 留空。工作流要求标签、检出的提交和远端 `master` 一致。Rust、EI 和 UI 源码版本必须与标签匹配。全部 30 个平台与 Python 作业使用[根安装脚本](../install.sh)构建，并对精确的标签源码执行上述安装态资格验证。全部作业通过后才开始发布。发布步骤下载 30 个安装包产物，核对校验和，并拒绝覆盖已有的 GitHub 发布。在公开仓库中调度发布。

审查套件源码与许可声明后，设置 `checker_kit_assets=true`，将检查器套件随该标签发布。标签工作流重新捕获套件，并使用精确标签产品归档和安装态资格证据验证两个平台。任一平台缺失或不匹配都会阻止所请求的发布。默认仍发布产品安装包。若要本地检查下载的候选产物，运行 `python3 scripts/verify_checker_kit_release.py --artifacts DIR --commit SHA --version VERSION --output FRESH_DIR`。

每个发布包包含记录产品版本、源码提交、操作系统、架构、Ubuntu 发行版和 Python 次版本的 `RELEASE.json`，以及覆盖已安装文件和发布身份的 `MANIFEST.sha256`。在发布凭据中记录经过审查的清单与外部校验和。不得为了勾选检查表而给未取得资格的开发快照打标签或发布。

IsosUI 构建本地浏览器包、托管浏览器包和终端客户端。产品归档包含本地浏览器包与终端客户端。IsOS 在 `/en/isos` 和 `/cn/isos` 提供本地包，并通过 `/isosui-runtime.json` 提供 API 地址；两个客户端都连接到 IsOS 服务。托管包供另行管理的网站使用，不是第二个产品安装程序。UI 资源沿用 `RELEASE.json` 中的产品版本和源码提交。

**客户端检查：**

```sh
# 在子 shell 中运行，完成后仍位于仓库根目录。
(
  cd ui
  npm ci
  npm test
  npm run typecheck
  npm run build
)
isos doctor # 然后验证已安装 Web 与 TUI 的连接。
```

**源码迭代：**

```sh
(cd ui && npm run dev) # webpack 监听源码变化，并保留本地文件系统缓存。
```

**标签构建：** 发布工作流在准确的标签源码目录运行 `./install.sh`；其 UI 构建在该作业中生成一次生产版本地、托管和 TUI 输出。安装脚本把构建好的本地及 TUI 文件复制到产品归档，并将其哈希记录在 `MANIFEST.sha256`。通过 `./install.sh --bundle /absolute/archive.tar.gz` 安装归档即可使用已发布文件，无需重新构建前端。开发服务器输出不能替代标签构建。

产物的 EI 运行时依赖取自已审查的 `ei/uv.lock`。安装器核对依赖制品摘要，再安装配套的 EI 和 foundation 本地 wheel。

**复用本地构建：** 从同一源码目录重复安装时，`install.sh` 会检查 Rust、EI 和 UI 源码及构建输入指纹，然后才复用现有输出；全新的发布作业没有这些标记，会执行构建。`--no-build` 是使用已取得资格的输出进行暂存且跳过所有构建步骤的明确方式。复用本地构建仅用于开发便利，不能代替发布资格检查；发布工作流的全新检出仍执行构建和要求的检查。

**UI 节点切换。** 升级使用 IsOS 外部 UI 工作进程的部署前，先使用旧版停止部署并确认 Stop。切换前用旧版移除保存图中的工作进程绑定并卸载停用的软件包，使用随产品交付的注册表中的服务器拥有 UI 节点。发行验收在源码构建及安装包中验证相同 Mock 图、已注册 UI 组件、按钮激活及带来源的文本提交。

<a id="doc-release-install-and-verify-a-published-bundle"></a>

## 安装并验证已发布包

日常使用请按[操作员安装指南][doc:isos.production]安装发行版。发布验证在全新的安装前缀下执行相同步骤，并记录已发布发行包的精确身份。

导出已取得资格的产品，并保留相邻 `.sha256` 作为外部校验和：

```sh
# 替换为已取得资格的版本、目标架构及绝对输出路径。
PRODUCT_VERSION="REPLACE_WITH_QUALIFIED_VERSION"
PRODUCT_ARCH="$(uname -m)" # 示例：Ubuntu 22.04 与 Python 3.10。
./install.sh --python-path /usr/bin/python3.10 --bundle-output \
  "/absolute/isos-${PRODUCT_VERSION}-linux-${PRODUCT_ARCH}-ubuntu-22.04-python-3.10.tar.gz"
```

在全新安装前缀中，对已发布字节运行 `isos doctor` 并完成 [Apply → Run → Stop 回放][doc:isos.first-deployment]，将所选发布身份与完整结果保存在发布回执中。确认损坏归档被拒绝时不会改变当前安装。

发布说明按版本和日期、操作者可见变化、支持的接口、安装或升级步骤、已知限制及可复现验证编写。已发布标签和产物保持不可变。

<!-- doc-links:start -->
[doc:isos.first-deployment]: <start_cn.md#doc-isos-first-deployment>
[doc:isos.production]: <start_cn.md#doc-isos-production>
[doc:packages.qualification-and-publication]: <api/package/qualification_cn.md#doc-packages-qualification-and-publication>
[doc:release:en]: <../docs/release.md>
[doc:sdk.package.package-release-contract]: <api/package/manifest_cn.md#doc-sdk-package-package-release-contract>
[doc:system.overview]: <architecture_cn.md>
<!-- doc-links:end -->
