# ADR-0002：分模块开源许可证（MPL-2.0 + AGPL-3.0-or-later）

- 状态：已采纳（2026-12-18）

## 背景

合厘希望（1）允许第三方在闭源/商业产品中集成客户端与核心，降低生态门槛；（2）确保服务端不会被拿去做闭源 SaaS 而不回馈社区；（3）保持项目本身永远开源、可自托管替代任何托管服务；（4）兼容 App Store 等应用商店分发（普通 GPL 在 iOS 上有额外冲突）。

## 决策

- 客户端 apps/heliya_app、SDK、crates/heliya-core、crates/heliya-importer：**MPL-2.0**（文件级 copyleft，可与闭源代码组合分发）。
- 服务端 services/heliya-server、未来 relay/官方服务端组件：**AGPL-3.0-or-later**。
- 文档与协议规范：**CC-BY-4.0**（代码示例沿用对应代码许可证）。
- 贡献者通过 **DCO**（Signed-off-by）确认原创/授权，无 CLA。
- 名称、Logo 保留商标权；修改版分发不得造成官方来源混淆。
- 当前不包含任何随手记或其他第三方项目的复制代码；第三方依赖保留各自许可证。

## 后果

- 正面：客户端生态可被商业集成；服务端修改/网络服务须开源；社区可自由分叉客户端/核心或全栈自托管。
- 代价：混合许可证需要文件级说明与法律审查（尤其将 MPL 核心静态链接进 AGPL 服务端的合规说明）；无法采用单一宽松许可证进行企业友好型双许可，除非取得全部版权贡献者同意。
- 未来若引入需要更强 copyleft 的共享组件，需按文件/模块清晰标注。

## 参考

- https://www.mozilla.org/en-US/MPL/2.0/ ；https://www.gnu.org/licenses/agpl-3.0.html ；https://developercertificate.org/
