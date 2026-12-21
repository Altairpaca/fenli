# 参与贡献

欢迎加入合厘（Heliya）！无论是修 bug、加功能、写文档、补充账单样本、做设计还是翻译，都非常感谢。

## 开始之前

1. 先搜索 Issue / Discussion，避免重复；大改动请先开 RFC Issue（模板见 .github/ISSUE_TEMPLATE）。
2. 阅读 [GOVERNANCE.md](./GOVERNANCE.md) 与 [LICENSES.md](./LICENSES.md)。
3. 不要提交真实账单、账号、Token、密码、服务器地址等敏感数据；测试样本必须脱敏。

## 开发环境

见 [README.md](./README.md) 的「本地开发」：

~~~bash
# Rust 核心、导入器、服务端
cargo test --workspace --all-targets
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all -- --check

# Flutter 客户端
cd apps/heliya_app
flutter pub get
flutter analyze
flutter test
~~~

## 提交规范

- Fork → 新建分支 → 提交 PR；一个 PR 聚焦一件事。
- 使用 Conventional Commits 风格：feat / fix / docs / test / refactor / chore，例如 feat(server): add reimbursement payout。
- 所有提交需使用 git commit -s 添加 Signed-off-by，即同意 DCO 1.1（https://developercertificate.org/）。无需 CLA。
- 涉及数据库结构变更：新增迁移文件，不要修改已发布迁移；确保旧数据可升级。
- 涉及金额、借贷、报销、报表：必须在 heliya-core 或服务端测试中覆盖；不要在 UI 另算一套口径。
- 涉及协议/API 破坏性变更：先写 RFC 并更新 docs/PROTOCOL_V0.1.md / docs/API.md，协议兼容至少保留 2 个 minor。
- 涉及导入规则：新增或修改测试样本（脱敏）并更新测试；保持解析结果确定性。
- 前端改动请附截图/录屏（桌面与窄屏各一），并确保不破坏 Windows/Web/移动端布局。

## 代码风格

- Rust：rustfmt 默认风格 + clippy 零警告；错误用 ApiError/CoreError，不 panic 处理用户输入；注释解释「为什么」而非「是什么」。
- Flutter/Dart：遵循 flutter_lints；组件拆分清晰，中文 UI 文案统一；金额使用 formatMinor/parseAmountToMinor，不写浮点运算。
- 命名：产品名统一写「合厘 Heliya」；数据库表/字段 snake_case；公开 API 使用 /api/v1。

## 安全漏洞

请不要在 Issue 里公开漏洞细节，按 [SECURITY.md](./SECURITY.md) 私下报告。

## 行为准则

参与本项目即表示同意遵守 [CODE_OF_CONDUCT.md](./CODE_OF_CONDUCT.md)。

## 第一次贡献推荐任务

- 在 docs/PARITY_CHECKLIST.md 中补充/核对随手记功能项；
- 为导入器补充一份脱敏的支付宝/微信账单格式样本与测试；
- 改进移动端/桌面端 UI 细节或无障碍体验；
- 翻译文档到英文，或改进 README；
- 在 Discussions 分享你的自托管部署经验。
