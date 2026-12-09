# 通过 CLI 调试节点

观察图节点的状态、输出值与调试接口。

<a id="doc-isos-first-use-debug-graph-nodes"></a>

## 调试图节点

应用并启动图后，在工作台 **图** 中选择节点。节点信息卡和检查器显示角色、准确的载荷类型，以及服务或动作关联的端口。对于当前运行中未修改的图，在检查器点击 **检查实时调试可用性**，或运行 `isos node info <node> --json` 并查看 `debug_capabilities`。图的调试设置允许发起检查或调用，具体操作仍由归属方准入。

| 角色 | CLI 操作 | 观察到的结果 |
| --- | --- | --- |
| 发布者 | `isos node echo <node> <output>` | 被动读取最新保留发布。 |
| 订阅者 | `isos node pub <node> <input> --file <file>` | 发送一条类型化输入，回复报告投递准入。 |
| 服务 | `isos node call <node> <endpoint> --id <id> --file <file>` | 返回与请求标识对应的结果。 |
| 动作 | `isos node action send/status/cancel` | 用目标标识提交、查询或请求取消。查询可返回结果和已声明的反馈。 |

先[构建并链接 SDK 示例包][doc:sdk.isos.run-the-single-file-example]，再应用并启动示例图。下面的缩放服务返回计算值。提交延迟缩放后，立即请求取消并查询状态。用 `status` 确认最终结果。

```bash
node=isos/ui/example/scale
printf '%s\n' '{"value":3}' | isos node call "$node" scale --id s1 --file -
printf '%s\n' '{"value":4}' | isos node action send "$node" scale_later --id g1 --file -
isos node action cancel "$node" scale_later --id g1
isos node action status "$node" scale_later --id g1
```

使用 isos serve --no-ui 启动 IsOS 服务器，再通过正常工作台/运行时控制 Apply 并 Run 所需图。诊断使用该服务器，不自行启动 worker。检查节点及已声明输出端口：

```sh
isos node list --owner ei
isos node list --json
isos node info ei/bridge/input/debug --json
isos node echo ei/bridge/input/debug activation --once --timeout 10
isos echo eos/primary/hardware/mock/arm_observer observation --count 5 --rate 5
```

`echo` 以 JSON Lines 输出变化的最新发布，媒体用摘要，跳过样本会报告。保留与可用性见[调试契约][doc:interfaces.server.isos.post-apiisosv1nodesdebug]。

```sh
# 读取一个变化样本；--count N 是互斥的替代方式。
# 有限读取未达到请求的样本数量时失败。
isos node echo ei/bridge/input/debug activation --once --timeout 10
# --timeout：整体轮询秒数；默认 30，范围 1–3600。
# 进行中的归属方请求最多可等待 12 秒 HTTP 超时。
# --rate：轮询 Hz；默认 5，范围 1–20。
```

Ctrl-C 仅分离，不停止部署。归属方失败、Stop 或 run/revision 变化结束读取。

**测试隔离输入：** 将已注册端口加入软件节点的 [debug_inputs][doc:sdk.node.debug-input-admission]，再保存、Apply 和 Run。示例使用 `ei/bridge/input/debug` 处的 `ei.bridge.input.trigger@v0.2`，输出不连接硬件。将以下新事件保存为 `payload.json`：

```json
{
  "event_id": "debug-1",
  "kind": "activate"
}
```

```sh
isos node pub ei/bridge/input/debug activation --file payload.json
cat payload.json | isos pub ei/bridge/input/debug activation --file -
```

每条命令发送一个消息；这两个示例是不同调用方式。发布不自动重试，成功只表示输入接纳，不表示任务或执行器完成。直接硬件/Dispatcher 发布及未声明调试输入会拒绝。测试后恢复空/省略的调试允许列表，并再次 Apply/Run。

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
  - [EI 首次使用](ei_cn.md)
  - [EOS 首次使用](eos_cn.md)
  - [MuJoCo 视觉模型演示](mujoco_cn.md)
  - [IsOS 软件包管理器](packages_cn.md)

</details>
<!-- doc-navigation:end -->

<!-- doc-links:start -->
[doc:interfaces.server.isos.post-apiisosv1nodesdebug]: <../../api/server/isos_cn.md#doc-interfaces-server-isos-post-apiisosv1nodesdebug>
[doc:isos.commands]: <../cli_cn.md>
[doc:project]: <../../../README_cn.md>
[doc:sdk.isos.run-the-single-file-example]: <../../specs/core/isos/node-sdk_cn.md#doc-sdk-isos-run-the-single-file-example>
[doc:sdk.node.debug-input-admission]: <../../api/node/registry-and-inspection_cn.md#doc-sdk-node-debug-input-admission>
<!-- doc-links:end -->
