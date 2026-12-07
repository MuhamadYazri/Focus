# Focus Sync Server

Keep your Focus tasks, categories, sessions, and settings synced in real time between **Desktop** and **Android** — privately on your own computer or home server.

---

## Quick Setup (5 Minutes)

You only need **[Docker](https://docs.docker.com/get-docker/)** installed on the machine that will stay on (a home server, Raspberry Pi, mini PC, or VPS).

### 1. Create your secret key
```bash
cp .env.example .env
```
Open `.env` and replace `FOCUS_SYNC_TOKEN` with a long, private password (keep it safe — you will paste it into the Focus app).

### 2. Start the server
```bash
docker compose up -d
```
That's it. The server runs quietly in the background and restarts automatically if your machine reboots.

### 3. Make it reachable from your phone
Expose `http://127.0.0.1:8080` over HTTPS using **Cloudflare Tunnel**, **Tailscale**, **Caddy**, or **Nginx** (e.g. `https://focus.yourdomain.com`).

### 4. Connect your devices
- **Desktop:** Open **Settings → Cloud & LAN sync**, enter your Server URL and API Token, turn on Cloud Sync, and click **Save & Sync**.
- **Android:** On Desktop, click **Cloud QR**. On Android, open **Profile → Cloud Sync → Scan Cloud QR**.

---

## Updating

```bash
git pull
docker compose up -d --build
```
Your saved data (`focus_sync_data` volume) and `.env` stay untouched.

---

<details>
<summary><strong>Technical Reference (Architecture, API & Configuration)</strong></summary>

### Stack & Sync Model
- **Runtime:** Rust (`axum` + `tokio`) with embedded **SQLite** (`WAL` mode, `synchronous = NORMAL`, `busy_timeout = 5000`).
- **Conflict Resolution:** Last-Write-Wins (LWW) per item by `updatedAt` epoch millis, soft-delete tombstones (`isDeleted`), session union by ID, and `datasetEpoch` for authoritative backup restores/resets.
- **Real-time Push:** Server-Sent Events (`GET /api/sync/events`) with `: keepalive` comments every `25s` to stay alive behind Cloudflare Tunnel's `100s` idle timeout.
- **Networking:** Binds to `127.0.0.1:${HOST_PORT:-8080}` by default so it is never exposed directly without a reverse proxy/tunnel.

### Environment Variables (`.env`)
| Variable | Default | Description |
| :--- | :--- | :--- |
| `FOCUS_SYNC_TOKEN` | *(required)* | Bearer token for all `/api/sync/*` endpoints (generate with `openssl rand -hex 32`). |
| `HOST_PORT` | `8080` | Localhost port published by Docker Compose. |
| `DB_PATH` | `/data/focus.db` | SQLite database path inside the container (`focus_sync_data` volume). |
| `PORT` | `8080` | Internal HTTP listen port inside the container. |

### HTTP & SSE Endpoints
All `/api/sync/*` routes require `Authorization: Bearer <FOCUS_SYNC_TOKEN>`.

| Method | Path | Purpose |
| :--- | :--- | :--- |
| `GET` | `/api/health` | Unauthenticated health check (`200 OK`) used by Docker healthcheck. |
| `GET` | `/api/sync/status` | Returns current `serverRev`, `datasetEpoch`, and item counts. |
| `GET` | `/api/sync/snapshot` | Fast read-only pull of the full dataset when client has no local edits. |
| `POST` | `/api/sync/exchange` | LWW merge of client packet into SQLite; broadcasts SSE `change` event on diff. |
| `POST` | `/api/sync/replace` | Authoritative wipe + insert (used for backup restore/reset); bumps `datasetEpoch`. |
| `GET` | `/api/sync/events` | SSE stream emitting `ready` (`serverRev`, `datasetEpoch`) and `change` (`originDeviceId`, `serverRev`, `datasetEpoch`). |

### Operations & Backup
- **Check health & logs:**
  ```bash
  docker compose ps
  docker logs --tail 50 focus-sync-server
  ```
- **Backup SQLite volume:**
  ```bash
  docker cp focus-sync-server:/data/focus.db ./focus-backup.db
  ```
- **Run tests locally:**
  ```bash
  cargo test
  ```

</details>
