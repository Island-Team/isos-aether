# MuJoCo 视觉模型演示

本指南从已能运行默认软件演示的 IsOS 开始。模拟器、机器人资源及模型服务均由操作员为 `demo-mujoco` 单独准备；它们不属于 IsOS 安装包。

<a id="model-controlled-robot-example"></a><a id="doc-isos-first-use-vision-model-robot-graph"></a>

## 视觉模型机器人图

标准[演示图](../../../config/graph-pool/demo-mujoco.nodes.json)遵循[机器人设计][doc:design.isos.robot]：

```mermaid
flowchart LR
  Inputs[全身状态 + 选定智能体视觉池 + 保留文本] --> Context[ei.cognition.context.robot@v0.2]
  Context --> Model[ei.cognition.model.llama@v0.2]
  Model --> Dispatch[ei.bridge.command.dispatch@v0.2]
  Dispatch --> Ingress[eos.interface.ingress.command@v0.2]
```

安装软件包后，在图库中打开 `demo-mujoco`。如果所选图库尚无此文件，运行 `isos graph new demo-mujoco --template demo-mujoco`。默认纯软件演示为 `demo`。

**安装与配置模拟器。** 使用演示所选的同一 IsOS 主目录或 profile。先准备[模拟器的构建依赖与 RoboCasa 资源](https://github.com/Island-Team/isos-mujoco-sim/blob/HEAD/docs_cn/start_cn.md)，并将 `MUJOCO_ROOT` 设为 MuJoCo 3.3.1 安装目录的绝对路径。检出目录和 IsOS 验证后的软件包存储各有自己的位置，安装命令会自动选择当前 IsOS 存储。

1. **发布版 IsOS。** 以下命令在默认用户安装目录中获取缺失的检出，然后调用软件包 CLI。已有检出会复用，使用自定义产品安装目录时可先设置 `ISOS_INSTALL_ROOT`。

```sh
sim_src="${ISOS_INSTALL_ROOT:-$HOME/.local/isos}/src/isos-mujoco-sim"
(
  set -e
  if [ ! -e "$sim_src" ]; then
    mkdir -p "$(dirname "$sim_src")"
    git clone https://github.com/Island-Team/isos-mujoco-sim.git "$sim_src"
  fi
  isos pkg install island/mujoco-sim --source "$sim_src" --version source --allow-source-build
)
```

2. **源码开发。** 从 IsOS 仓库根目录运行。先将 `sim_src` 设为已准备的检出路径，本仓库默认使用相邻检出。安装成功后，CLI 会在当前配置中记录规范化的绝对路径。

```sh
sim_src=../isos-mujoco-sim
./isos pkg install island/mujoco-sim --source "$sim_src" --version source --allow-source-build
```

3. **配置已安装的软件包。** 审查依赖与构建计划，然后运行 `isos pkg configure island/mujoco-sim@source --service robocasa`。从源码运行时使用 `./isos`。

保存的演示在每个 MuJoCo 节点和适配器引用中使用 `version:"source"`，并在 `requirements.packages` 中使用 `source`；管理器读取该源码版本下已安装并通过验证的文件。按照[软件包配置][doc:packages.configure-and-compose]设置已安装 RoboCasa 服务的资源、Python 解释器、机器人与任务。提交的演示使用 `PandaOmron`；硬件清单摘要必须与配置的机器人匹配。

**使用已发布的模拟器软件包。** 如果有兼容的签名版本，先在选定的 home 中[安装精确版本][doc:packages]，再复制演示图。独立 home 或 profile 需相应调整下列路径。将 `release` 设为已安装的精确版本。脚本在副本中更新每处软件包版本引用，并保留共享演示图。

```sh
# Set the exact installed release and paths in the selected home.
release=REPLACE_WITH_INSTALLED_VERSION
template=config/graph-pool/demo-mujoco.nodes.json
draft=config/graph-pool/my-mujoco-release.nodes.json

python3 - "$release" "$template" "$draft" <<'PYCODE'
import json
import sys
from pathlib import Path

version, template, draft = sys.argv[1:]
package = "island/mujoco-sim"
graph = json.loads(Path(template).read_text())

def replace_pin(value):
    if isinstance(value, dict):
        if value.get("id") == package and value.get("version") == "source":
            value["version"] = version
        for item in value.values():
            replace_pin(item)
    elif isinstance(value, list):
        for item in value:
            replace_pin(item)

replace_pin(graph)
graph["requirements"]["packages"][package] = version
with Path(draft).open("x") as output:
    json.dump(graph, output, indent=2)
    output.write("\n")
PYCODE

isos pkg configure "island/mujoco-sim@$release" --service robocasa
isos graph check my-mujoco-release
```

Apply 已通过 Check 的副本，并打开 `my-mujoco-release`。如果 Check 拒绝硬件清单或服务声明，根据已安装模拟器的发现结果重新组合图。

**运行已准备的演示。** 使用已配置并保存的图名。对于使用源码选择器的随附图：

```sh
isos graph check demo-mujoco && isos graph apply demo-mujoco
isos deployment start
isos status
isos deployment stop
```

所选服务就绪后，可在工作台提交目标。查看当前运行的模型监视器和 Dispatcher 回执，最后确认 Stop。

**检查已安装的模拟器类型。** 节点卡使用已安装软件包中的声明。如果卡片报告缺少命令端点，请从包含执行器服务声明的源码重新安装 `source`，然后重新加载图目录。演示使用有界服务提交执行器设定值。若要查看动作卡，请打开 [SDK 示例图][doc:sdk.isos.run-the-single-file-example]。

**验证模拟器服务。** Apply 并启动演示后，检查移动底座服务，发送持续 50 毫秒的零轴指令，并读取独立观测。成功的收据确认适配器已接受设定值。演示只开放四个执行器的 `command` 端点。重新生成其他机器人的图时，按需在选定实例上设置 `debug_endpoints`，然后重新 Apply。

```sh
base=eos/primary/hardware/base/mobile-base
isos node info "$base" --json
printf '%s\n' '{"axes":{"x":0,"y":0,"yaw":0},"lease_ms":50}' |
  isos node call "$base" command --id base-neutral --deadline-ms 5000 --file -
isos node echo "$base" observation --once --timeout 15
```

**为其他机器人组合图：** 使用软件包 `tools/robot_graph.py` 发现硬件，然后：

```sh
ei/.venv/bin/python scripts/robot_graph.py FRAGMENT.json --model-port 18011 --output GRAPH.nodes.json
# 已登记源码目录的发现结果若带数字引用，
# 将每个 MuJoCo 节点／适配器包版本设为 source，再刷新：
isos pkg requirements --graph GRAPH.nodes.json
```

审查并保存到选定 home 图池，验证并 Apply 精确修订。

**llama 推理：** 外部视觉 llama.cpp 地址／端口及可选模型别名。默认直接模式 `enable_thinking=false`；仅在提供方支持时改为 `true`。推理输出从不作为执行器命令。

**相机：** 默认 1280×720，可调整分辨率、采集频率和 JPEG 质量。智能体视图分池保留；单个选定视图经有身份栅栏的二进制 JPEG 通道送入模型。

**模型相机选择：** 重绑图像接口资源，或组合时用 `--model-camera DEVICE_ID`。仅独立自由相机连接 UI Monitor。

**边界／调优：** 源 payload、池／资源、模型图像／请求限制超限拒绝，不静默缩小。组合器保留设置；在配置面板调优、Apply 并重新 Run。

Run 已验证／Apply 的图并等待实际归属方／硬件就绪。在 Monitor 或文本节点中，**发送目标**保留意图，**开始**启动有限会话。检查会话状态与命令；这些不验证任务成功。

**停止控制：** 取消会话并关闭已触及 Dispatcher 的准入；需新 Run 后才能重启该控制器。

**停止部署：** Monitor 工具栏在全屏仍可用；返回完整物理 Stop 结果。

**`iteration_limit`：** 配置动作预算耗尽，需再次显式 Start。

**完成 EOS 回执：** 适配器命令已完成，不代表目标成功。

**编辑本地副本。** 使用 `isos graph new my-mujoco --template demo-mujoco` 新建图库条目，再打开该条目并保存节点或布局修改。每个 home 或 profile 拥有自己的图库。保存图格式无效或存在冲突时，编辑器会拒绝打开。修改后对精确保存修订重新 Check 和 Apply。

<!-- doc-reading:start -->
**上一级：** [项目 README][doc:project] → [IsOS 命令行指南][doc:isos.commands]
<!-- doc-reading:end -->

<!-- doc-navigation:start -->
<details>
<summary>目录：start/cli</summary>

浏览本目录的文档及下级目录。

- [上级目录](../)
- 同级文档：
  - [IsOS 命令参考](commands_cn.md)
  - [CLI 配置与本地文件](configuration_cn.md)
  - [通过 CLI 调试节点](debug_cn.md)
  - [EI 首次使用](ei_cn.md)
  - [EOS 首次使用](eos_cn.md)
  - [IsOS 软件包管理器](packages_cn.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:design.isos.robot]: <../../specs/core/isos/robot_cn.md>
[doc:isos.commands]: <../cli_cn.md>
[doc:packages]: <packages_cn.md>
[doc:packages.configure-and-compose]: <packages_cn.md#doc-packages-configure-and-compose>
[doc:project]: <../../../README_cn.md>
[doc:sdk.isos.run-the-single-file-example]: <../../specs/core/isos/node-sdk_cn.md#doc-sdk-isos-run-the-single-file-example>
<!-- doc-links:end -->
