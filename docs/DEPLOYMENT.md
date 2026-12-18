# 部署与运维指南（自托管）

## 1. 环境要求

- Linux x86_64/arm64、macOS 或 Windows（Docker Desktop / WSL2）；或直接运行 Rust 二进制。
- Docker 24+ 与 docker compose v2（推荐）。
- 端口：默认 8787（可通过 FENLI_PORT 修改）。

## 2. Docker Compose 一键部署

~~~bash
git clone https://github.com/Altairpaca/fenli.git
cd fenli
cp .env.example .env
# 建议编辑 .env：设置端口、是否允许注册、首启管理员等
docker compose up -d --build
~~~

第一次构建需要拉取 Rust/Flutter 构建镜像，耗时较长；之后可复用缓存。

访问 http://主机IP:8787 打开 Web 客户端。数据保存在 Docker 卷 fenli-data（容器内 /data/fenli.db）。

### 关闭自助注册（家庭/团队）

~~~env
FENLI_ALLOW_REGISTRATION=false
FENLI_BOOTSTRAP_USER=admin
FENLI_BOOTSTRAP_PASSWORD=请换成强密码
~~~

仅在数据库没有任何用户时创建一次管理员。之后管理员可登录，其他成员需要……（当前版本：管理员可临时将 FENLI_ALLOW_REGISTRATION=true 让成员自行注册，再添加为账本成员；邀请链接/管理员创建用户将在后续版本加入）。

## 3. 不使用 Docker：直接运行二进制（开发者）

~~~bash
cargo build --release -p fenli-server
FENLI_DB_URL="sqlite:///var/lib/fenli/fenli.db?mode=rwc" \
FENLI_BIND="0.0.0.0:8787" \
FENLI_WEB_DIR="/opt/fenli/web" \
./target/release/fenli-server
~~~

- FENLI_DB_URL：SQLite 文件地址；默认 sqlite://fenli.db
- FENLI_BIND：监听地址；默认 0.0.0.0:8787
- FENLI_WEB_DIR：Flutter Web 构建产物路径（可选）
- FENLI_ALLOW_REGISTRATION：true/false
- FENLI_SESSION_DAYS：会话有效天数（默认 30）
- FENLI_CORS_ORIGINS：逗号分隔允许来源；默认 *（使用 Bearer Token，无 Cookie）
- FENLI_BOOTSTRAP_USER / FENLI_BOOTSTRAP_PASSWORD：首次启动管理员

## 4. HTTPS 与内网穿透

**公网/不可信网络必须使用 HTTPS**。推荐方式：

1. **Tailscale / headscale**：组网后通过 Tailnet IP 或 MagicDNS 访问，可用 tailscale serve 提供 HTTPS。
2. **frp / nginx / Caddy**：反向代理到 127.0.0.1:8787；Caddy 自动申请证书。转发时保留 Host、X-Forwarded-Proto。
3. **Cloudflare Tunnel**：cloudflared 将服务映射到 HTTPS 域名。

Nginx 示例：

~~~nginx
server {
    listen 443 ssl http2;
    server_name fenli.example.com;
    ssl_certificate     /etc/ssl/fullchain.pem;
    ssl_certificate_key /etc/ssl/privkey.pem;
    client_max_body_size 25m;
    location / {
        proxy_pass http://127.0.0.1:8787;
        proxy_http_version 1.1;
        proxy_set_header Host $host;
        proxy_set_header X-Forwarded-Proto $scheme;
        proxy_set_header X-Real-IP $remote_addr;
    }
}
~~~

客户端登录页填写 https://fenli.example.com 或 Tailnet 地址即可。Web 端默认使用当前页面同源地址。

## 5. 备份与恢复

- 数据文件：容器卷内 /data/fenli.db（WAL 模式可能附带 fenli.db-wal、fenli.db-shm）。
- 建议定期备份（先停服或使用 SQLite 在线备份命令）：

~~~bash
# 在宿主机上（示例：使用 docker 卷名 fenli_fenli-data）
docker compose stop fenli
docker run --rm -v fenli_fenli-data:/data -v "$(pwd)/backup:/backup" alpine \
  tar czf /backup/fenli-$(date +%F).tar.gz -C /data .
docker compose start fenli
~~~

- 恢复：停止服务，将备份解压回数据卷，再启动；请在测试环境先验证。
- 应用内导出：导入与导出页可导出账本 JSON 完整备份与 CSV（单账本级别，账户/交易/借贷/报销等），可用于迁移或二次分析；暂不支持 JSON 备份直接恢复（后续版本加入）。

## 6. 升级

~~~bash
git pull
docker compose up -d --build
~~~

服务启动时自动执行数据库迁移；升级前请先备份数据卷。SQLite 版本向前迁移，不会自动降级。

## 7. 反向代理与安全清单

- [ ] 使用 HTTPS，限制访问来源（Tailscale/firewall/认证网关）
- [ ] 关闭或按需开放注册；使用强密码管理员
- [ ] 限制上传大小（反向代理 client_max_body_size 25m）
- [ ] 定期备份并做恢复演练
- [ ] 不要把 fenli.db 暴露在 Web 目录
- [ ] 关注 GitHub Security Advisory 与版本更新

## 8. 已知限制（v0.1.0-alpha）

- 仅 SQLite；无 PostgreSQL、无多实例共享存储。
- 无 E2EE/数据库静态加密；无内置 TLS（请用反向代理）。
- 无应用内 JSON 备份一键恢复；无对象存储自动备份。
- 无官方 Docker Hub/GHCR 镜像发布（需从源码构建；后续发布）。
