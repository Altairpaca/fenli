# 架构设计

## 1. 目标与原则

- **本地优先/数据自主**：自托管优先，用户数据只保存在自己选择的服务器与设备；客户端不依赖任何第三方云服务。
- **单一账本内核**：所有金额、余额、预算、借贷、报销与报表口径集中在 Rust 核心（crates/heliya-core），任何客户端与接口不得另算一套。
- **复式记账**：所有交易由平衡分录（posting）组成，借贷必相等；支持审计与完整性校验。
- **渐进式去中心化**：先交付中心化自托管服务器并把核心功能/测试做扎实；随后在同一 op-log 模型上增加局域网配对同步与 E2EE（见 docs/PROTOCOL_V0.1.md）。
- **开源可共创**：客户端/核心 MPL-2.0，服务端 AGPL-3.0-or-later；协议与数据格式公开，第三方可独立实现。

## 2. 组件

### 2.1 客户端 apps/heliya_app（Flutter）

- UI 与状态：Material 3，自研轻量状态管理（AppState + AppScope）；顶部/底部导航适配手机与桌面宽屏。
- 网络层（lib/api.dart）：HTTP JSON + Multipart 上传，Bearer Token 会话；Web 端默认同源服务器，移动/桌面端可配置服务器地址。
- 数据模型（lib/models.dart）：与 API 字段一一映射；金额统一以整数 minor units 表示，显示与输入转换集中在 formatMinor / parseAmountToMinor。
- 平台差异：
  - Android/iOS/Windows/Web 共用业务代码；
  - iOS/Windows 需要各自平台构建（当前开发环境为 Linux，CI 可在对应平台补充构建任务）；
  - Android 自动记账将通过平台通道调用 Kotlin NotificationListenerService/短信/无障碍能力（路线图）。

### 2.2 共享核心 crates/heliya-core（Rust，MPL-2.0）

- 模型：Ledger、Account、Category、Transaction、Posting、Budget、Loan、LoanRepayment、Reimbursement*、Role。
- 规则：
  - 每笔交易至少两条 posting；每条 posting 只能引用账户或分类之一；同币种 posting 合计必须为 0；
  - 借方为正、贷方为负：资产增加记借（+）、减少记贷（-）；负债增加记贷（-）、减少记借（+）；费用增加记借（+）、冲减记贷（-）；收入增加记贷（-），报表取反为正收入；
  - validate_postings_against 校验账户/分类归属账本、未归档、非系统（普通记账）、币种等于账本本位币。
- 业务分录构造（均有单测）：
  - expense: 资产 -金额，费用分类 +金额；
  - refund: 资产 +金额，原费用分类 -金额（冲减支出）；
  - income: 资产 +金额，收入分类 -金额；
  - transfer: 转出账户 -金额，转入账户 +金额；
  - loan_lend: 应收借出款 +本金，资金账户 -本金；
  - loan_borrow: 资金账户 +本金，应付借入款 -本金；
  - loan_repayment：
    - 借出收回：资金账户 +(本金+利息)，应收 -本金，利息收入分类 -利息；
    - 借入偿还：应付 +本金，利息支出分类 +利息，资金账户 -(本金+利息)；
  - reimbursement_claim: 报销应收款 +合计，各原费用分类 -对应金额；
  - reimbursement_payout: 收款资产账户 +金额，报销应收款 -金额。
- 报表：
  - summarize：对区间内非作废交易的分类 posting 汇总；费用分类取和（退款/报销冲减可为负），收入分类取负和为收入；月度趋势；分类排行。
  - account_balances：账户期权初余额 + 所有非作废账户 posting；
  - net_worth：资产余额合计、负债余额取反为“欠款”、净资产 = 资产 + 负债余额（负债余额为负）；
  - budget_spent：总预算=区间费用净额；分类预算=该分类净支出。

### 2.3 导入器 crates/heliya-importer（Rust，MPL-2.0）

- 输入：文件名/字节（CSV、XLSX/XLS）。
- 解码：UTF-8（去 BOM）或 GB18030 回退；XLSX 使用 calamine 读取首个工作表并忽略空行。
- 自动识别：扫描表头行（含交易时间/金额/收支字段）；根据表头/前言区分 alipay / wechat / generic。
- 标准化：日期（支持 YYYY-MM-DD/YYYY/MM/DD 及带时间字符串）、金额（去除 ¥ 等符号，整数分）、收支方向、退款识别、忽略不计收支/失败交易、商户/商品/支付方式/交易单号/备注。
- 去重（服务端）：交易单号优先，缺失时由来源+日期+类型+金额+对手+商品+支付方式生成 SHA-256 指纹，写入 transactions.external_id；重复预览标记、提交跳过。
- 分类（服务端）：分类名直接命中 → 内置常见商户关键词规则 → 用户指定默认分类 → 其他/其他收入。

### 2.4 服务端 services/heliya-server（Rust，AGPL-3.0-or-later）

- 技术栈：Axum 0.8、Tokio、SQLx 0.8（SQLite）、Argon2、Serde、tower-http（CORS、Trace、静态文件、压缩）。
- 启动：读取环境变量；初始化 SQLite 连接池（自动建库、开启外键）；运行内嵌迁移（sqlx::migrate!）；可选首次启动管理员；监听 HTTP；若 HELIYA_WEB_DIR/index.html 存在则作为静态站点并提供 SPA fallback，否则返回启动提示页。
- 认证：Argon2 密码哈希；登录生成 32 字节随机 Token，服务端保存其 SHA-256；sessions 带过期时间；AuthUser extractor 校验 Bearer Token。
- 鉴权：每个账本接口先调用 get_membership 查角色，再按操作要求 require_edit / require_approve / require_manage_ledger / require_audit；查询均限制在 ledger_id 范围内，防跨账本访问。
- 数据表：users、sessions、ledgers、memberships、accounts、categories、transactions、postings、budgets、loans、loan_repayments、reimbursements、reimbursement_items、reimbursement_payouts、audit_logs（见 migrations/0001_init.sql）。
- 事务：写操作（创建交易/借贷/报销/导入/成员变更等）在 SQLite 事务中完成；任何错误整体回滚。
- 系统账户/分类：按 system_key 在账本内唯一；首次借贷/报销时写入并标 is_system；普通交易接口拒绝使用系统账户和系统分类。
- 审计：关键动作写入 audit_logs（JSON 详情）；仅 owner/admin/auditor 可查看。
- 静态 Web：HELIYA_WEB_DIR 指向 Flutter Web 构建产物；服务端不依赖外部 CDN（默认 Flutter Web 可能需要 fonts.gstatic.com 的 Roboto/Noto 字体，离线环境建议评估打包本地字体）。

### 2.5 当前与目标部署形态

| 形态 | 状态 | 说明 |
|---|---|---|
| 自托管中心化服务器（SQLite） | ✅ 当前 | Docker 一键部署；Web 由同进程托管；Android/iOS/Windows 客户端连接该服务器 |
| 官方托管服务器 | ⏳ 规划 | 与自托管同代码、可选；开源承诺不变 |
| 局域网 P2P / 混合（去中心化） | ⏳ 规划（M4） | 设备发现/配对/签名 op-log 同步；协议草案见 docs/PROTOCOL_V0.1.md |
| E2EE 账本 | ⏳ 规划（M3） | 账本密钥只存在成员设备；与 P2P/服务器模式兼容 |

## 3. 关键取舍

1. **先中心化，后去中心化**：中心化服务器能最快把记账、权限、导入导出与一致性做好，并与现有 LedgerNest 经验衔接；P2P 作为同一套账本内核/协议的增量能力，不阻塞早期用户使用。
2. **先 SQLite**：自托管个人/家庭规模足够，单文件便于备份；服务端通过 SQLx 隔离 SQL，PostgreSQL 作为后续适配。
3. **单二进制 + Flutter**：服务端 Rust 单文件便于部署；Flutter 一套 UI 覆盖四端；核心 Rust 通过 FFI 复用到客户端是下一步（当前客户端是纯 Dart API 客户端，不直接嵌入核心）。
4. **不做“随手记克隆”**：界面、品牌、代码全部原创；只做数据格式兼容（用户自行导出的账单文件）。
5. **审计优先于物理删除**：交易作废保留记录并排除在所有统计外；系统交易不能直接编辑/作废；原始交易被报销单引用时禁止作废。

## 4. 安全与隐私现状

- 密码/Session 安全见 SECURITY.md；当前无 E2EE、无静态数据库加密（可依赖磁盘/卷加密与主机访问控制）。
- 默认允许注册（自托管可通过 HELIYA_ALLOW_REGISTRATION=false 关闭）。
- 公网部署必须放 HTTPS 反向代理；建议配合 Tailscale/frp/Cloudflare Tunnel 做内网穿透与访问控制。
- 客户端会把 Token 存在平台本地存储（shared_preferences）；不要在共享设备上保持登录。

## 5. 演进路线与 ADR

- [ADR-0001 技术栈](./adr/0001-tech-stack.md)
- [ADR-0002 许可证](./adr/0002-license.md)
- [ADR-0003 账本与一致性模型](./adr/0003-ledger-consistency.md)
- [ADR-0004 中心化优先](./adr/0004-centralized-first.md)
- [ADR-0005 导入与迁移策略](./adr/0005-import-strategy.md)
