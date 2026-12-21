# HTTP API 文档（v0.1）

基础路径：/api/v1；除注册/登录/健康检查外均需请求头 Authorization: Bearer <token>。
请求/响应为 UTF-8 JSON（导入与导出除外）。金额字段均为整数最小货币单位（CNY 为分）。日期为 YYYY-MM-DD；时间为 RFC3339。

错误响应：

~~~json
{ "error": { "code": "invalid_argument", "message": "金额必须大于 0" } }
~~~

常见状态码：400 invalid_argument / unbalanced_postings；401 unauthorized；403 forbidden；404 not_found；409 conflict；500 internal_error。

## 认证

| 方法 | 路径 | 说明 |
|---|---|---|
| POST | /auth/register | body: username(3-32 字母数字_.-), password(8-128), display_name?；返回 token、expires_at、user |
| POST | /auth/login | body: username, password；返回同上 |
| POST | /auth/logout | 撤销当前 token |
| GET | /auth/me | 当前用户 |

## 账本与成员

| 方法 | 路径 | 权限 | 说明 |
|---|---|---|---|
| GET | /ledgers | 登录用户 | 我加入的未归档账本（含 role） |
| POST | /ledgers | 登录用户 | body: name(1-64), base_currency?=CNY, timezone?=Asia/Shanghai；创建者成为 owner；自动初始化默认分类与“现金”账户 |
| GET | /ledgers/{id} | 成员 | 账本详情（含 role） |
| PATCH | /ledgers/{id} | owner/admin | 修改 name/timezone/archived；暂不支持修改 base_currency |
| GET | /ledgers/{id}/members | 成员 | 成员列表 |
| POST | /ledgers/{id}/members | owner/admin | body: username, role（不能为 owner；admin 不能分配 admin/owner）；目标用户需已注册 |
| PATCH | /ledgers/{id}/members/{user_id} | owner/admin | body: role；不能修改 owner；不能操作同级/更高级成员 |
| DELETE | /ledgers/{id}/members/{user_id} | owner/admin | 不能移除 owner；admin 不能移除 admin |
| POST | /ledgers/{id}/transfer-ownership | owner | body: user_id（必须是现有成员）；原 owner 变为 admin |

角色：owner、admin、editor、approver、viewer、auditor。权限：编辑=owner/admin/editor；审批=owner/admin/approver；成员/账本管理=owner/admin（部分仅 owner）；审计=owner/admin/auditor。

## 账户与分类

| 方法 | 路径 | 权限 | 说明 |
|---|---|---|---|
| GET | /ledgers/{id}/accounts | 成员 | 全部账户（含系统账户，is_system 标识） |
| POST | /ledgers/{id}/accounts | editor+ | body: name, subtype（cash/debit_card/credit_card/e_wallet/receivable/payable/investment/other）, opening_balance_minor? |
| PATCH | /ledgers/{id}/accounts/{account_id} | editor+ | name?, subtype?, opening_balance_minor?, archived?；系统账户禁止修改 |
| GET | /ledgers/{id}/categories | 成员 | 全部类别（含系统分类） |
| POST | /ledgers/{id}/categories | editor+ | body: name, kind（expense/income）, parent_id?, icon?, color? |
| PATCH | /ledgers/{id}/categories/{category_id} | editor+ | name?, parent_id?, icon?, color?, sort_order?, archived?；系统分类禁止修改 |

账户类型到会计类别：credit_card/payable → 负债(liability)；其余 → 资产(asset)。当前账户币种=账本本位币。

## 交易

| 方法 | 路径 | 权限 | 说明 |
|---|---|---|---|
| GET | /ledgers/{id}/transactions | 成员 | query: from,to,account_id,category_id,kind,q,limit(<=500),offset,include_voided；返回数组，每项为交易字段 + postings |
| POST | /ledgers/{id}/transactions | editor+ | body 见下；返回 201 + 交易与 postings |
| GET | /ledgers/{id}/transactions/{txn_id} | 成员 | 交易详情 |
| PUT | /ledgers/{id}/transactions/{txn_id} | editor+ | 仅简单交易（expense/income/transfer/refund/adjustment）可改；重建 postings |
| DELETE | /ledgers/{id}/transactions/{txn_id} | editor+ | 软作废（记 voided_at）；系统交易或已被有效报销引用的交易拒绝；返回作废后的交易 |

创建/更新请求体（kind 为内部标签枚举）：

- 支出：{ "kind": "expense", "account_id", "category_id"(须为支出分类), "amount_minor" > 0, "occurred_on", "payee"?, "note"? }
- 收入：kind=income，category_id 须为收入分类。
- 转账：{ "kind": "transfer", "from_account_id", "to_account_id"(不同), "amount_minor" > 0, "occurred_on", "note"? }
- 退款：kind=refund，category_id 为原支出分类；分录为资产+、费用分类-。
- 调整：kind=adjustment，account_id、category_id（非系统分类）、amount_minor 带符号（不能为 0）。

occurred_on 省略时默认服务器当前 UTC 日期。所有账户/分类必须属于当前账本、未归档；普通交易不能使用系统账户/分类。
交易列表项示例：

~~~json
{
  "id": "…", "ledger_id": "…", "kind": "expense", "occurred_on": "2026-12-18",
  "payee": "早餐店", "note": "早餐", "source": "manual", "external_id": null,
  "created_by": "…", "created_at": "…", "updated_at": "…", "voided_at": null,
  "loan_id": null, "reimbursement_id": null,
  "postings": [
    { "id": "…", "transaction_id": "…", "account_id": "…", "category_id": null, "amount_minor": -1250, "currency": "CNY", "memo": null },
    { "id": "…", "transaction_id": "…", "account_id": null, "category_id": "…", "amount_minor": 1250, "currency": "CNY", "memo": null }
  ]
}
~~~

## 预算与报表

| 方法 | 路径 | 权限 | 说明 |
|---|---|---|---|
| GET | /ledgers/{id}/budgets?month=YYYY-MM | 成员 | 返回预算数组，含 spent_minor、category_name；无 month 用当前 UTC 月 |
| PUT | /ledgers/{id}/budgets | editor+ | body: month, category_id?（省略=总预算，否则支出分类）, amount_minor >= 0；upsert |
| GET | /ledgers/{id}/reports/summary?from=&to= | 成员 | 返回 from,to,base_currency,summary{income_minor,expense_minor,net_minor,by_category[],monthly[]}, balances[], net_worth{assets_minor,liabilities_minor,net_minor,currency} |

报表口径见 docs/ARCHITECTURE.md。日期省略时 from=当月 1 日、to=当前 UTC 日。

## 借贷

| 方法 | 路径 | 权限 | 说明 |
|---|---|---|---|
| GET | /ledgers/{id}/loans | 成员 | 借贷列表（含 outstanding_principal_minor、repaid_principal_minor、repaid_interest_minor、is_overdue、repayments） |
| POST | /ledgers/{id}/loans | editor+ | body: direction(lending/borrowing), counterparty, principal_minor>0, account_id(资产账户), start_date?, due_date?, interest_rate_bps?(0-100000), note? |
| GET | /ledgers/{id}/loans/{loan_id} | 成员 | 详情 |
| POST | /ledgers/{id}/loans/{loan_id}/repayments | editor+ | body: account_id(资产账户), principal_minor>=0, interest_minor?>=0, occurred_on?, note?；principal+interest>0 且 principal<=剩余本金；本金还清后状态 settled |

借出/借入时自动生成应收/应付系统账户（loan_receivable/loan_payable）；利息使用系统分类 interest_income/interest_expense。对应交易类型 loan_lend/loan_borrow/loan_repayment 不能通过普通交易接口编辑/作废。

## 报销

| 方法 | 路径 | 权限 | 说明 |
|---|---|---|---|
| GET | /ledgers/{id}/reimbursements | 成员 | 列表（含 paid_minor、remaining_minor、items、payouts） |
| POST | /ledgers/{id}/reimbursements | editor+ | body: title, items:[{transaction_id, amount_minor}], note?；items 必须是非作废、非拆分（单一支出分类）的支出交易，且合计不超过可报销余额；账本仅一名成员时自动批准 |
| GET | /ledgers/{id}/reimbursements/{id} | 成员 | 详情 |
| POST | /ledgers/{id}/reimbursements/{id}/approve | owner/admin/approver | 批准待审批报销单，生成报销应收与费用冲减分录（reimbursement_claim）；已批准则幂等返回 |
| POST | /ledgers/{id}/reimbursements/{id}/reject | owner/admin/approver | 仅 pending 可驳回，不影响账本 |
| POST | /ledgers/{id}/reimbursements/{id}/payout | editor+ | body: account_id(资产账户), amount_minor>0, occurred_on?, note?；累计不超过 total；状态变为 partially_paid/paid |

## 导入、导出、审计

| 方法 | 路径 | 权限 | 说明 |
|---|---|---|---|
| POST | /ledgers/{id}/imports/preview | editor+ | multipart/form-data，字段 file；自动识别支付宝/微信/通用账单，返回 source、skipped_*、warnings、rows（含 duplicate 标记与 external_id） |
| POST | /ledgers/{id}/imports/commit | editor+ | multipart，字段 file、account_id（资产账户）、default_expense_category_id?、default_income_category_id?、skip_duplicates?(默认 true)；返回 imported、skipped_duplicates 等 |
| GET | /ledgers/{id}/export?format=json\|csv | 成员 | json=完整账本备份（账本/账户/分类/交易/postings/预算/借贷/报销/成员）；csv=UTF-8 带 BOM 的非作废交易汇总；带 Content-Disposition 文件名 |
| GET | /ledgers/{id}/audit?limit=&offset= | owner/admin/auditor | 审计日志（按时间倒序） |

导入去重：优先 external_id = source:交易单号；无交易单号时 source:auto:<sha256>；重复交易在预览中标记 duplicate=true，提交默认跳过。导入交易 source="import:<source>"，记账员/管理员/审计可区分。

## 其他

- GET /health → { status: "ok", service: "heliya-server", version }
- 未知 /api/* 路径返回 JSON 404。
- 静态站点：若 HELIYA_WEB_DIR 存在 index.html，则 / 与其他非 API 路径回退到 Web 应用；否则 / 返回启动说明页。
