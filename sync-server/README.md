# Focus Sync Server

Lightweight self-hosted sync server (Rust Axum + SQLite WAL + SSE) for **Focus-Native** Desktop and Android.

## Quickstart (Docker Compose)

1. Copy the example environment file and set a strong random Bearer token (and change `HOST_PORT` if `8080` is already in use):
   ```bash
   cp .env.example .env
   # Edit .env and replace FOCUS_SYNC_TOKEN with a strong random secret (e.g. `openssl rand -hex 32`)
   ```

2. Start the server (bound to `127.0.0.1:${HOST_PORT:-8080}`):
   ```bash
   docker compose up -d
   ```

3. Expose `http://127.0.0.1:<HOST_PORT>` over HTTPS using your reverse proxy or Cloudflare Tunnel (for example `https://focus.example.com`).
   - SSE streams (`/api/sync/events`) emit a `: keepalive` comment every 25 seconds to stay alive behind Cloudflare Tunnel's 100s idle timeout.

4. Pair your devices:
   - **Desktop:** Open **Settings → Device sync**, enter your Server URL (`https://focus.example.com`) and API Token, enable Cloud Sync, and click **Save & Sync**.
   - **Android:** Click **Phone QR** on Desktop and scan it from **Settings → Cloud Sync → Scan Cloud QR** on Android.
