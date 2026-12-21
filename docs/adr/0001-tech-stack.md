# ADR-0001：技术栈（Flutter + Rust + Axum + SQLite）

- 状态：已采纳（2026-12-18）
- 取代：无

## 背景

合厘需要覆盖 Android、iOS、Windows、Web 四个客户端，且要有一个可在个人 VPS/家庭服务器上低成本部署、便于备份与迁移的服务端。记账核心需要精确的金额/借贷计算与严格的测试；未来还需要把同一套账本/同步内核复用到客户端与 P2P 模式。团队/个人维护者希望主要使用一套高质量工具链，减少重复实现与安全面。

## 决策

- 客户端 UI：**Flutter**（Material 3），一套业务代码覆盖 Android/iOS/Windows/Web；先走 HTTP API，后续通过 flutter_rust_bridge 嵌入 Rust 核心与同步引擎。
- 核心/导入器/服务端：**Rust**（edition 2021），服务端用 Axum 0.8 + Tokio + SQLx 0.8 + SQLite（WAL）；导入器使用 csv/encoding_rs/calamine。
- 金额表示：整数最小货币单位（i64 minor units），不用浮点。
- 数据库：先 SQLite 单文件，通过 SQLx 隔离 SQL 方言，PostgreSQL 作为后续可选后端。
- 部署：Rust 单二进制同时托管 API 与 Flutter Web 构建产物；Docker 多阶段构建；单数据卷。

## 后果

- 优点：客户端四端一致且开发快；Rust 服务端性能/内存占用低，单二进制+Docker 易自托管；核心测试可共享给未来客户端 FFI/P2P。
- 代价：Flutter Web 包体较大（约数 MB JS + CanvasKit/fonts）；移动端原生能力（通知监听/短信）需要平台通道；SQLite 并发写入有限，多实例/大规模需迁移 PostgreSQL；当前客户端不直接嵌入 Rust 核心，后续 FFI 需要处理构建链（iOS/Android/Windows/Web WASM 分别处理）。

## 备选方案

- React Native/Expo：生态大，但桌面（Windows）与 Web 一致性不如 Flutter；对 Rust FFI/同步客户端仍需额外桥接。
- Kotlin Multiplatform Compose：原生/桌面支持好，但 iOS/Web 集成成本高、生态较新。
- 纯 Web PWA：部署最简单，但不满足原生 Android 通知监听/体验与离线/系统集成。
- Go + PostgreSQL：部署简单，但核心金额/同步逻辑与客户端共享困难；PostgreSQL 对个人自托管成本更高。
- 服务端内嵌 Flutter Web 的替代：单独前端 Nginx——增加部署组件，不适合一条 compose 启动。

## 后续评审点

- 何时引入 flutter_rust_bridge 与 WASM 核心；SQLite → PostgreSQL 的抽象边界与迁移测试；是否打包本地字体/CDN 依赖。
