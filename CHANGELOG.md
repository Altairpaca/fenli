# 更新日志

本项目遵循 [Keep a Changelog](https://keepachangelog.com/zh-CN/1.1.0/) 与语义化版本。

## [未发布]

### Changed

- 项目由「分厘 Fenli」更名为「合厘 Heliya」：Rust crate/二进制、Flutter 包名与应用标识（`com.heliya.*`）、Docker 镜像/卷/服务名、环境变量（`HELIYA_*`）、默认数据库文件（`heliya.db`）、导出与备份文件名/格式标识（`heliya-backup`）、界面文案、文档与 GitHub 仓库链接同步更新。
- 升级提示：自 v0.1.0-alpha 部署迁移时，请将 `FENLI_*` 环境变量改为 `HELIYA_*`，并把数据库文件迁移到新的 `HELIYA_DB_URL` 路径。

## [0.1.0-alpha] - 2026-12-18

首个可运行版本：自托管服务端 + 四端 Flutter 客户端工程。

### Added

- Rust workspace：heliya-core（复式记账、报表、校验）、heliya-importer（支付宝/微信/通用账单解析）、heliya-server（Axum + SQLx + SQLite）。
- 服务端 REST API（/api/v1）：注册/登录/登出/me；账本；成员/角色（owner/admin/editor/approver/viewer/auditor）与所有权转移；账户；分类；交易 CRUD/作废；预算；报表；借贷与还款；报销提交/审批/驳回/到账；导入预览/提交；CSV/JSON 导出；审计日志。
- Flutter 客户端（apps/heliya_app）：Android / iOS / Windows / Web 工程；登录与服务器设置；账本切换与创建；概览；账单明细与搜索筛选；记一笔/编辑/作废；报表；预算；借贷；报销；账户/分类管理；成员与角色；导入/导出；设置。
- 复用：创建账本自动初始化默认分类与「现金」账户；借贷/报销按需创建系统账户与系统分类。
- Docker 多阶段构建（Rust 服务端 + Flutter Web）、docker-compose、.env.example。
- GitHub Actions CI（Rust fmt/test/clippy、Flutter analyze/test/web、Docker build）。
- 文档：README、架构、PRD、功能对照清单、协议草案、API、部署、ADR、治理与安全文档。
- 自动化测试：heliya-core 9、heliya-importer 4、服务端 API 集成测试 2（覆盖完整流程）、Flutter widget 测试。

### Known limitations

- 仅中心化服务器模式；局域网 P2P / 去中心化同步尚未实现（仅协议草案）。
- 数据库仅 SQLite；PostgreSQL 适配计划中。
- 随手记官方导出格式导入、Android 自动记账、E2EE、邀请链接尚未实现。
- 客户端单机离线缓存尚未实现（需要连接自托管服务器）。
- iOS/Windows 仅工程脚手架与普通 Flutter 代码，未在 Linux 开发环境实际构建验证；Android debug APK 构建验证见仓库发布说明。
- Android/iOS 为方便局域网自托管允许明文 HTTP，公网部署请使用 HTTPS。
