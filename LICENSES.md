# 合厘 Heliya 许可证说明

合厘采用**分模块 copyleft** 策略，在保护社区回馈的同时兼顾应用商店分发与生态集成：

| 范围 | 许可证 | 文件 |
|---|---|---|
| 客户端 apps/heliya_app、Dart SDK、Flutter 前端代码 | Mozilla Public License 2.0 (MPL-2.0) | [LICENSE](./LICENSE) |
| 共享核心 crates/heliya-core、crates/heliya-importer、crates/sdk（及未来客户端共享 crates） | MPL-2.0 | [LICENSE](./LICENSE) |
| 服务端 services/heliya-server、services/relay（以及未来官方托管服务端代码） | GNU Affero General Public License v3.0 or later (AGPL-3.0-or-later) | [licenses/AGPL-3.0.txt](./licenses/AGPL-3.0.txt)；services/heliya-server/Cargo.toml 中声明 |
| 文档、协议规范、测试向量 | Creative Commons Attribution 4.0 (CC-BY-4.0) | 文档内注明来源即可 |
| 名称「合厘 / Heliya」、Logo 与视觉标识 | 保留商标权，不随代码许可证授权；见下 | — |

## 各许可证的含义（简述，不构成法律意见）

- **MPL-2.0**：文件级弱 copyleft。你修改了 MPL 覆盖的文件并分发时，需要公开这些文件的源码；可以把 MPL 代码与闭源代码组合分发，适用于客户端上架应用商店与生态集成。
- **AGPL-3.0-or-later**：强 copyleft。分发修改版或通过网络向用户提供服务时，需要向用户提供对应源码（包括服务端修改），防止有人拿合厘服务端做闭源 SaaS 而不回馈社区。
- 第三方依赖保留各自许可证（Rust crates 见 Cargo.lock / cargo-deny；Flutter 包见 pubspec.lock）；当前实现不包含任何第三方项目的复制代码。
- 贡献者通过 DCO（Developer Certificate of Origin 1.1）确认贡献为其原创或有权按上述许可证提交，不要求签署 CLA。

## 名称与品牌

- 「Heliya」「合厘」及相关 Logo 为项目品牌标识；根据代码许可证分发修改版时，请保留原始版权与许可证声明；若发布修改版并造成用户混淆，请更名并使用自己的标识。
- 本项目与随手记（Feidee / 随手科技）无关联、未获其背书。文档中对随手记的提及仅用于功能兼容与数据迁移的事实说明。

## 商业使用

- 客户端/核心（MPL-2.0）可与闭源产品组合，只需遵守 MPL 对修改文件的开源义务。
- 服务端（AGPL-3.0-or-later）可用于内部自托管；若修改后作为网络服务对外提供，需按 AGPL 向用户提供对应源码。
- 如未来需要双许可/商业授权，须由项目维护者与版权贡献者另行协商并取得同意。
