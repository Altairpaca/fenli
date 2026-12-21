# 合厘同步协议草案（v0.1，规划）

> 状态：**规划草案**。当前发布版本（v0.1.0-alpha）只实现中心化服务器模式（HTTP + 会话），尚未实现本协议中的 op-log、E2EE 与局域网 P2P 同步。本文件用于锁定未来实现方向，欢迎在 RFC 中讨论。

## 1. 设计目标

- 账本最终一致、可审计、可独立验证；离线可用不丢数据、不破坏会计不变量。
- 支持三种拓扑：Server / Hybrid / P2P；支持 Server-readable 与 E2EE 两种信任模式；每账本可选 Flexible / Strict 一致性策略。
- 传输可替换：先 mDNS + TLS WebSocket，后续可评估 iroh/QUIC。

## 2. 一致性模型

- 每账本为独立命名空间；单条 Operation 原子应用。
- **不变量**（所有副本/服务端在应用前校验，违反即拒绝并记录 rejected_ops）：
  1. 每笔交易分录非空、至少两条、每条仅引用账户或分类之一、金额非零；
  2. 同一币种分录之和为 0；
  3. 引用的账户/分类存在、属于该账本、未被归档；普通 op 不能直接写系统账户/分类；
  4. 角色 ACL 允许该 actor 执行该操作（ACL 以签名 op 维护，按因果序生效）；
  5. 业务状态机合法（如报销只能 pending→approved/rejected；payout 总额不超过 total；还款本金不超过剩余本金）。
- **交易不可变**：过账后修改金额/分类 = 追加冲销/调整 op 并引用原 op；物理删除不进入同步。
- **并发**：
  - 并发创建的交易全部保留（不同 op_id），余额由全部有效 postings 求和；
  - 同一交易的并发修订保留全部历史；当前视图由 (hlc.wall, hlc.counter, actor_id, op_id) 全序决定胜者，败者进入冲突列表供人工查看；
  - 元数据（账户/分类/预算/目标/名称等）采用字段级 LWW 寄存器（HLC + 哈希平局）；删除为 tombstone；
  - 审批等状态机并发终态按同一全序取一个并在 UI 标记冲突，或对某些流程要求在线 Strict 模式。
- **一致性策略**：
  - Flexible（默认）：本地写入立即成功，后台同步；分区恢复后收敛（强最终一致 SEC）；
  - Strict：写入需服务器/领导者确认；离线进入草稿队列；
  - Local-only：不参与同步，可后续升级。
- 不承诺「去中心化 + 任意分区 + 强一致」——那违反 CAP。

## 3. Operation 格式（草案）

使用 Canonical CBOR（RFC 8949 deterministic）编码；金额为整数最小单位；签名 Ed25519。

~~~text
Operation {
  op_id:      BLAKE3(canonical_cbor(header + payload))  // 内容寻址
  ledger_id:  UUID
  actor_id:   用户身份公钥指纹
  device_id:  设备公钥指纹
  hlc:        (wall_millis u64, counter u32)
  seq:        可选：服务器/领导者分配的每账本单调序号
  deps:       [op_id...]   // 因果依赖（本设备已见的 heads/前序 op）
  schema:     协议版本（当前草案 1）
  kind:       txn.create | txn.revise | txn.reverse | acl.grant | acl.revoke | key.rotate | meta.set ...
  payload:    Canonical CBOR
  sig:        Ed25519(ledger_id || header_hash || payload_hash)
}
~~~

- **消息幂等**：接收方按 op_id 去重；重复投递/重放无副作用。
- **状态根**：state_hash = BLAKE3(state_root(ledger, applied_op_ids))；每次同步会话交换 (heads, state_hash)；不一致时按 DAG 补齐 op 重放；可选对 op 集做 Merkle 根以二分定位缺失。
- **快照**：基于已确认前缀生成签名快照（状态 + 已应用 op 摘要）；新设备先拉快照再补增量；旧 op 按策略归档。

## 4. 同步会话（草案）

1. 传输连接（TLS 1.3 + 自签证书指纹固定，或 Noise XX）；版本协商；
2. 双向认证：设备密钥挑战签名 + 成员能力令牌；
3. 交换账本头：ledger_id、协议版本、密钥版本、heads、最大 HLC、state_hash/快照摘要；
4. 交换缺失 op 摘要/游标（HLC 范围或向量摘要），按 DAG 拓扑序批量推拉；
5. 接收方验证签名、ACL、不变量后原子应用；返回 accepted/rejected/conflict；
6. 双向完成后再次交换 heads/state_hash；不一致时重放/二分；
7. 新设备可先获取快照，再补齐快照之后的增量。

**离线队列**：本地 outbox 持久化；重连按依赖顺序发送；指数退避。**Strict 模式**需 ack 后才显示已提交。

## 5. 局域网发现、配对、验证（草案）

- **发现**：原生端 mDNS/NSD 发布 _ledger-sync._tcp.local；TXT 仅含协议版本、ledger_id 哈希、device_id 哈希、能力位；**不广播账本名称、用户名、余额、账单**。可选 UDP 组播兜底。浏览器不支持 mDNS/UDP，Web 端通过服务器/中继或 WebRTC 配对。
- **配对**：邀请者生成一次性二维码/口令（含 ledger_id、邀请 token、临时公钥、有效期）；新设备扫码 → 双向认证 → 登记设备公钥（校验邀请权限）；也支持手动 host:port + 配对码。
- **连接安全**：强制加密；验证设备挑战签名；拒绝未知/已撤销/角色不足设备；展示短指纹防中间人。
- **广播**：新 op 只推送 heads 摘要，正文按需通过加密连接拉取；不默认广播完整余额/账单。
- **验证 UI**：账本体检（op 数、最后同步、对等节点状态、state_hash 一致性、冲突列表、审计导出）。
- **中继**：不内置 NAT 穿透；文档提供 Tailscale/headless ZeroTier/frp/Cloudflare Tunnel；中继只转发加密帧（盲中继）。

## 6. 身份、角色与 E2EE（草案）

- 用户主密钥/设备密钥为 Ed25519；设备通过恢复码/已授权设备配对加入；身份可绑定到服务器账号用于发现与登录，但不强制中心身份。
- 账本级角色：owner / admin / editor / approver / viewer / auditor；ACL 变更作为签名 op 记录。
- E2EE：账本主密钥随机生成；用成员设备公钥封装（X25519/HPKE）；服务端/中继只存密文 op 与最少元数据；成员移除生成新密钥版本（旧成员无法解密未来数据，历史数据可读性需提示，可选重加密）。

## 7. 实现阶段

| 阶段 | 内容 |
|---|---|
| 当前 (v0.1) | 中心化服务器 HTTP API + SQLite + 角色；op-log 未启用 |
| M3 | E2EE 密钥包与服务端盲存储；Strict 模式序号；邀请链接/Passkey |
| M4 | 协议 v1：签名 op-log、HLC、冲突展示、状态根；mDNS 发现、二维码配对、局域网直连同步；网络模拟器/混沌测试 |
| M5 | 可选中继、iroh/QUIC 评估、浏览器 WebRTC 配对、第三方实现兼容测试向量 |

## 8. 待讨论问题（RFC 征集）

- 修改/作废交易用「冲销+新建」还是「修订 op + 确定性胜者」为主？（当前倾向于不可变+冲销为主，冲突修订仅用于元数据/备注）
- 大账本快照/归档策略与客户端存储增长；
- E2EE 下搜索/统计完全客户端计算带来的性能与索引方案；
- 多设备密钥恢复与成员撤销的 UX。
