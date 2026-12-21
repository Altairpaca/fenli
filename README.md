<div align="center">

# 合厘 Heliya

**合厘不差，账本自由。**

开源、本地优先、可自部署的多端记账平台 —— 面向个人、家庭与小微团队的随手记替代品。

[![CI](https://github.com/Altairpaca/heliya/actions/workflows/ci.yml/badge.svg)](https://github.com/Altairpaca/heliya/actions/workflows/ci.yml)
[![License: MPL-2.0 / AGPL-3.0](https://img.shields.io/badge/license-MPL--2.0%20%2B%20AGPL--3.0-0F766E.svg)](./LICENSES.md)
[![Flutter](https://img.shields.io/badge/Flutter-Android%20%7C%20iOS%20%7C%20Windows%20%7C%20Web-02569B?logo=flutter)](https://flutter.dev)
[![Rust](https://img.shields.io/badge/Rust-Axum%20%7C%20SQLite%20%7C%20SQLx-000000?logo=rust)](https://www.rust-lang.org)

[下载 v0.1.0-alpha（更名前构建）](https://github.com/Altairpaca/heliya/releases/tag/v0.1.0) · [在线文档](./docs) · [参与讨论](https://github.com/Altairpaca/heliya/discussions)

</div>

---

> **更名说明**：项目已由「分厘 Fenli」更名为「合厘 Heliya」。v0.1.0-alpha 发布得更早，其附件仍使用旧名与 `FENLI_*` 环境变量，仅作历史版本保留；从下一个版本起将统一提供 Heliya 命名的构建。

## 界面预览

以下截图来自本仓库自托管实例 + Flutter Web 构建产物（Playwright 驱动 Chromium 实际走通登录、建账本、记账、预算、借贷、报销、账户管理、导出等流程）：

| 概览仪表盘 | 账单明细 |
|---|---|
| ![概览](docs/screenshots/01-overview.png) | ![明细](docs/screenshots/02-transactions.png) |

| 收支报表 | 借贷管理 |
|---|---|
| ![报表](docs/screenshots/03-reports.png) | ![借贷](docs/screenshots/04-loans.png) |

| 报销跟踪 | 移动端适配 |
|---|---|
| ![报销](docs/screenshots/05-reimbursements.png) | ![移动端](docs/screenshots/12-mobile-overview.png) |

> 更多截图见 docs/screenshots/。

## 为什么是合厘

随手记陪伴了很多人多年，但它的付费墙、私有接口与封闭数据让人不舒服。合厘要做的是**把随手记该有的体验完整做出来，同时把所有付费功能免费开源**：

- **多账本、多账户、多币种**：个人、家庭、旅行、副业各自独立，账户与分类跟随账本。
- **复式记账内核**：所有交易生成平衡分录，余额、报表、预算、借贷、报销共享同一套口径，账目可审计。
- **借贷与报销全免费**：借出/借入、还款、利息、逾期提醒；垫付报销、审批流、部分到账；报销自动冲减支出而非虚增收入。
- **自托管**：一条 Docker 命令启动自己的服务器，SQLite 数据文件完全在自己手里；Web 端由同一服务托管。
- **四端**：Flutter 客户端覆盖 Android / iOS / Windows / Web。Android 端可加通知监听自动记账（规划中，见路线图）。
- **导入导出不锁定**：支持支付宝、微信支付、通用 CSV/Excel 账单导入与去重；支持账本 JSON 完整备份与 CSV 导出；后续支持随手记导出格式迁移。
- **开源共治**：客户端/SDK 与核心 MPL-2.0，服务端 AGPL-3.0-or-later；DCO 贡献，不要求 CLA。

> 合厘是原创开源项目，与随手记及其关联方无任何关系。我们不使用其商标、素材或私有接口。

## 当前状态（v0.1.0-alpha / 第一个可运行版本）

**已经可用**

- Rust 核心（crates/heliya-core）：复式记账、分录校验、余额/收支汇总、预算口径、借贷利息、报销冲减；金额全部使用整数最小货币单位，不用浮点。
- 导入器（crates/heliya-importer）：自动识别支付宝 CSV、微信支付 CSV/XLSX 与通用 CSV，支持 GBK/UTF-8、表头前说明行、退款/中性/失败交易处理与重复导入跳过。
- 自托管服务端（services/heliya-server，Axum + SQLx + SQLite）：
  - 账号注册/登录/登出（Argon2 密码哈希、可撤销会话 Token）、可选关闭注册与首启管理员；
  - 账本、成员与 6 种角色（owner/admin/editor/approver/viewer/auditor）、邀请添加成员、所有权转移；
  - 账户、分类、交易（支出/收入/转账/退款/调整）、预算；
  - 借贷（借出/借入/还款/利息/逾期计算）；
  - 报销（关联原支出、审批/驳回、部分/全部到账、自动冲减支出）；
  - 报表汇总、资产负债、账户余额；CSV / JSON 导出；审计日志；
  - 账单导入预览与提交（多部分表单上传）。
- Flutter 客户端（apps/heliya_app）：登录/注册/服务器设置、账本切换与创建、概览仪表盘、账单明细与搜索筛选、记一笔/编辑/作废、报表（环形图与分类排行）、预算、借贷、报销、账户/分类管理、成员与角色、导入/导出、设置；适配手机与桌面宽屏。
- 自动化测试与验证：Rust 核心/导入器 13 个单测 + 服务端 2 个端到端集成测试（覆盖认证、角色越权、完整记账、借贷、报销、报表、导出、审计、所有权转移）；Flutter analyze 零问题 + widget 测试；Flutter Web release 构建与 Playwright 真实浏览器流程验证（登录、建账本、记账、预算、借贷/还款、报销/到账、账户管理、导出下载）；Android debug/release APK 构建验证。

**正在/计划中（路线图，详见 [ROADMAP.md](./ROADMAP.md)）**

- Android 通知监听自动记账（通知 + 银行短信 + 可选无障碍 + 官方账单对账）与待确认收件箱；
- 更多导入格式：随手记导出 CSV/XLS/XLSX、KBF 备份、钱迹、银行账单；导入字段映射界面与规则学习；
- 局域网发现/配对与去中心化同步（op-log 协议见 [docs/PROTOCOL_V0.1.md](./docs/PROTOCOL_V0.1.md)，当前主线先做中心化服务器）；
- PostgreSQL 后端（当前 SQLite 单机已可自托管）；
- E2EE、邀请链接、密码找回/改密、Passkey/TOTP；
- iOS App Store / Google Play / Windows 安装包签名发布；
- 随手记功能对照清单逐项补齐（见 [docs/PARITY_CHECKLIST.md](./docs/PARITY_CHECKLIST.md)）。

## 快速开始（Docker 自托管）

~~~bash
cp .env.example .env
# 可选：编辑 .env 设置 HELIYA_PORT、关闭注册或设置首启管理员
docker compose up -d --build
~~~

启动后访问：

- Web 客户端：http://localhost:8787
- 健康检查：http://localhost:8787/health
- API 基础：http://localhost:8787/api/v1

首次打开 Web 端 → 创建账号 → 创建账本，即可开始记账。数据持久化在 Docker 卷 heliya-data 的 /data/heliya.db 中。

> 默认允许自助注册；家庭/团队使用可以设置 HELIYA_ALLOW_REGISTRATION=false，并在 .env 中配置 HELIYA_BOOTSTRAP_USER / HELIYA_BOOTSTRAP_PASSWORD（仅在数据库没有任何用户时创建一次）。

### 反向代理 / 内网穿透

服务端只使用标准 HTTP/WebSocket，可放在 nginx / Caddy 后面，或通过 Tailscale、ZeroTier、frp、Cloudflare Tunnel 暴露到内网/公网。**请优先使用 HTTPS**，尤其在公网访问时；Android/iOS 客户端当前为方便局域网自托管允许了明文 HTTP，生产环境建议在客户端填写 https:// 地址。

更多部署与备份说明见 [docs/DEPLOYMENT.md](./docs/DEPLOYMENT.md)。

## 本地开发

### 环境

- Rust stable（1.90+ 即可，CI 用 stable）
- Flutter 3.50+ / Dart 3.14+
- Android SDK（构建 APK 时）、Docker（可选）

### 运行服务端

~~~bash
# 终端 1：启动后端（默认 127.0.0.1:8787，数据文件 heliya.db）
HELIYA_DB_URL="sqlite://heliya.db?mode=rwc" HELIYA_BIND=127.0.0.1:8787 cargo run -p heliya-server

# 运行全部 Rust 测试
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
~~~

启动时设置 HELIYA_WEB_DIR=apps/heliya_app/build/web 即可让服务端同时托管 Web 客户端；不设置时访问 / 会看到启动提示页。

### 运行 Flutter 客户端

~~~bash
cd apps/heliya_app
flutter pub get
flutter run -d chrome          # Web 开发（需要 Chrome）
flutter run -d windows         # Windows 桌面（在 Windows 上）
flutter run                    # Android / iOS 设备或模拟器
flutter test
flutter analyze
flutter build web --release    # 产物在 build/web
flutter build apk --release    # Android APK
~~~

Web 端默认连接当前站点地址；移动端/桌面端可在登录页的「服务器设置」里填写自托管地址（例如 http://192.168.1.10:8787）。

## 仓库结构

~~~
heliya/
├── apps/heliya_app/            # Flutter 客户端（Android / iOS / Windows / Web）
├── crates/
│   ├── heliya-core/            # 复式记账、报表、校验（Rust，MPL-2.0）
│   └── heliya-importer/        # 支付宝/微信/通用账单导入（Rust，MPL-2.0）
├── services/heliya-server/     # 自托管服务端（Axum + SQLx + SQLite，AGPL-3.0-or-later）
├── docs/                      # 产品、架构、协议、部署、ADR
├── licenses/                  # AGPL-3.0 等许可证全文
├── Dockerfile / docker-compose.yml / .env.example
└── .github/                   # CI 与 issue/PR 模板
~~~

## 架构一览

~~~mermaid
flowchart LR
    subgraph Clients["Flutter 客户端：Android · iOS · Windows · Web"]
        UI[UI / 状态管理] --> API[HTTP API Client]
    end
    API -->|HTTPS / JSON / Multipart| Server[Rust Axum 服务端]
    subgraph Server["services/heliya-server"]
        Auth[认证 / 会话] --> Routes[路由与权限校验]
        Routes --> CoreCrate[heliya-core 复式记账 / 报表]
        Routes --> ImportCrate[heliya-importer 账单解析]
        Routes --> DB[(SQLite / heliya.db)]
    end
~~~

- **金额**：i64 最小货币单位（人民币为“分”），汇率预留；不使用浮点。
- **账本模型**：资产/负债类 postings 与收入/支出分类 postings 组成平衡分录；支出/退款/报销/借贷的借贷方向集中在 heliya-core 里单测覆盖。
- **权限**：所有账本接口先查 memberships；编辑/审批/管理/审计分别校验角色；系统生成的借贷/报销交易不可通过普通交易接口修改或作废。
- **审计**：交易、借贷、报销、成员、账本、导入等关键操作写入 audit_logs。

更多设计见 [docs/ARCHITECTURE.md](./docs/ARCHITECTURE.md)，协议规划见 [docs/PROTOCOL_V0.1.md](./docs/PROTOCOL_V0.1.md)。

## 数据与金额口径（重要）

- 报表中的「支出」是各支出分类分录的净额：**退款、报销确认会自动冲减原支出分类**；「收入」只统计收入分类。
- 报销流程：提交（待审批，不影响账本）→ 批准（生成「报销应收 + 原支出分类冲减」分录）→ 到账（资产账户增加、报销应收减少）。报销到账**不计为收入**，不会虚增收支。
- 借贷流程：借出（应收增加、资金账户减少）；借入（资金账户增加、应付增加）；还款按本金/利息拆分，利息分别进入系统收入/支出分类；不影响非利息本金统计。
- 信用卡等负债账户余额为负（欠款）；净资产 = 资产余额 + 负债余额（即资产 - 负债）。
- 默认分类与「现金」账户在创建账本时自动初始化；系统账户（应收借出款、应付借入款、报销应收款）与系统分类（利息收入/利息支出）由流程按需创建，不出现在手动记账可选项里。

## 开源许可证

合厘采用分模块开源策略，详见 [LICENSES.md](./LICENSES.md)：

| 模块 | 许可证 |
|---|---|
| 客户端 apps/heliya_app、SDK、crates/heliya-core、crates/heliya-importer | MPL-2.0 |
| 服务端 services/heliya-server、relay（未来） | AGPL-3.0-or-later |
| 文档与协议规范 | CC-BY-4.0（代码示例沿用对应代码许可证） |

- 贡献请遵循 DCO（提交 Signed-off-by），无需签署 CLA；见 [CONTRIBUTING.md](./CONTRIBUTING.md)。
- 本项目不包含任何随手记的代码、素材或私有接口调用；导入器解析的是用户自行导出的账单文件。

## 参与共建

合厘还在早期，非常需要以下方向的贡献者：

- Rust：账本内核、导入解析器、E2EE、同步协议、PostgreSQL 后端；
- Flutter：UI/UX、移动端体验、桌面端、组件测试；
- Android：通知监听/短信/无障碍自动记账、保活与权限引导；
- 数据：更多账单格式样本（已脱敏）、随手记功能对照；
- 文档、翻译、测试、社区与设计。

开始之前请阅读 [CONTRIBUTING.md](./CONTRIBUTING.md) 与 [GOVERNANCE.md](./GOVERNANCE.md)。想讨论大改动请先开 Discussion 或 RFC Issue。

## 致谢与参考

- 开源记账社区：VeriFin、BeeCount、Heji、MoneyBook、ezBookkeeping、SmartLedger、auto-ledger 等项目在功能设计与账单解析上的公开探索。
- 技术生态：Rust / Axum / SQLx / SQLite / Flutter / Material 3。

---

**合厘不差，账本自由。** 如果合厘对你有用，欢迎 Star、提 Issue、写 PR，或者把它部署到你自己的服务器上。
