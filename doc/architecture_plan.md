# Kite — Spesifikasi Arsitektur & Rencana Implementasi

**Kite** adalah aplikasi desktop API client yang ringan, cepat, dan Git-friendly untuk pengujian protokol **HTTP (CRUD penuh)**, **Server-Sent Events (SSE)**, dan **WebSocket (WS/WSS)** — dibangun dengan **Tauri v2 (Rust)** dan **Svelte 5**.

---

## 1. Ringkasan Keputusan Desain

| Aspek | Keputusan |
| :--- | :--- |
| **Nama Aplikasi** | **Kite** |
| **Lokasi Proyek** | `/home/angg/Projects/Desktop/Kite` |
| **Platform & Runtime** | Desktop App lintas platform (Linux, macOS, Windows) menggunakan **Tauri v2** (Rust backend + OS WebView) |
| **Frontend Stack** | **Svelte 5** (Runes), **TypeScript**, **Tailwind CSS**, **CodeMirror 6** |
| **Penyimpanan Data** | **Hybrid**: File **YAML** lokal Git-friendly untuk Collections & Environments + **SQLite** lokal untuk History, Cookies, & State |
| **HTTP (CRUD)** | Lengkap: `GET`, `POST`, `PUT`, `PATCH`, `DELETE`, `HEAD`, `OPTIONS` + custom method; Body (`JSON`, `multipart/form-data` + file upload, `x-www-form-urlencoded`, `Raw`, `Binary`); Auth (`Bearer`, `Basic`, `API Key`); Cookies; Timeout; toggle SSL/TLS verify |
| **SSE (Real-time)** | Developer-grade: mendukung `GET` **dan** `POST + Body + Custom Headers` (AI/LLM streaming & MCP), parsing field (`event`/`id`/`data`/`retry`), live search/filter, auto-reconnect (`Last-Event-ID`) |
| **WebSocket** | `ws://` & `wss://`, custom handshake headers, subprotocols, kirim `Text`/`JSON`/`Binary`, preset pesan tersimpan, ping/pong & latency, filter arah (`Sent`/`Received`), auto-reconnect |
| **Environments & Secrets** | Multi-environment (`dev`/`staging`/`prod`), interpolasi `{{var}}` di seluruh field (HTTP/SSE/WS), pemisahan **Git-Safe Secrets** di file lokal yang di-gitignore (`.kite/secrets.<env>.yaml`) |
| **Scripting & Testing** | Full JS Pre-request & Post-response via **Embedded QuickJS (`rquickjs`)** di Rust, API bersih (`req`, `res`, `env`, `test`, `expect`, `crypto`), memory/timeout limit, dan **Workspace Trust** |
| **Import / Export** | Paste cURL -> Request, Copy as cURL / `fetch`, Import **Postman v2.1** & **OpenAPI 3.x** ke struktur direktori YAML |
| **Jaringan & Memori** | System/Custom HTTP(S) Proxy, proteksi response besar (`>5 MB` tidak langsung dirender penuh di editor; tawarkan preview parsial atau *Save to file*) |
| **UX & Ergonomi** | Multi-tab request, split pane horizontal/vertikal, Command Palette (`Ctrl+K`), tema Dark / Light / System |
| **Kebijakan Dependensi** | Wajib **LTS / Stable only** (Node.js LTS, Rust `stable`, seluruh crate Rust & paket npm versi rilis stabil & terawat; tanpa `alpha`/`beta`/`rc`/`nightly`) |

---

## 2. Arsitektur Sistem

```mermaid
flowchart TB
    subgraph UI["Frontend (Svelte 5 + TypeScript + Tailwind + CodeMirror 6)"]
        Tabs["Multi-Tab Workspace & Split Pane"]
        Sidebar["Collection Tree / History / Env Switcher"]
        ReqEd["Request Editor (HTTP / SSE / WS + Script Tab)"]
        ResView["Response Viewer & Virtualized Stream Log"]
        CmdPal["Command Palette (Ctrl+K)"]
    end

    subgraph IPC["Tauri v2 Bridge"]
        Cmds["Invoke Commands (Async RPC)"]
        Chans["Tauri Channels (High-Throughput Stream Events)"]
    end

    subgraph Core["Rust Core Backend"]
        VarEngine["Template Engine ({{var}} + Git-Safe Secrets)"]
        ScriptEngine["QuickJS Sandbox (rquickjs + Workspace Trust)"]
        HttpEngine["HTTP Engine (reqwest + rustls + Proxy + Size Guard)"]
        SseEngine["SSE Engine (reqwest stream + RFC SSE Parser)"]
        WsEngine["WebSocket Engine (tokio-tungstenite + Active Sessions)"]
        YamlStore["YAML Workspace & Collection FS Engine"]
        SqliteStore["SQLite Store (History, Cookies, Trust, App State)"]
        Importers["Importers/Exporters (cURL, Postman v2.1, OpenAPI 3.x)"]
    end

    UI <--> Cmds
    Chans --> ResView
    Cmds --> Core
    HttpEngine --> SqliteStore
    SseEngine --> Chans
    WsEngine --> Chans
    ScriptEngine --> VarEngine
    HttpEngine --> VarEngine
    SseEngine --> VarEngine
    WsEngine --> VarEngine
    Importers --> YamlStore
```

### Prinsip Desain Ringan
1. **Zero Node/Electron bloat**: Binary Tauri memakai OS WebView (`webkit2gtk-4.1` di Linux, WKWebView di macOS, WebView2 di Windows).
2. **Backpressure & Memory Guard**:
   - HTTP response `> 5 MB` di-stream ke file sementara di Rust; frontend hanya menerima metadata + preview aman (misal 256 KB pertama) dan tombol **Save to File** atau **Load Full**.
   - SSE & WebSocket menggunakan `tauri::ipc::Channel` dengan ring-buffer terbatasi di memori (default 2.000–5.000 event terbaru di UI + virtualized scrolling) agar tab tetap 60fps walau menerima ratusan pesan per detik.
3. **Semua I/O Jaringan & Script di Rust**: Tidak terhalang CORS browser, mendukung custom headers di WebSocket handshake & SSE POST, dan isolasi keamanan script ketat.
4. **Standar Dependensi LTS / Stable**:
   - Runtime menggunakan **Node.js LTS** (misal v24 LTS) dan **Rust `stable`** (bukan `nightly`/`beta`), dengan `pnpm-lock.yaml` & `Cargo.lock` selalu di-commit.
   - Seluruh library frontend (`svelte` 5.x, `vite`, `typescript`, `tailwindcss`, `@codemirror/*` 6.x) dan crate backend (`tauri` 2.x, `tokio` 1.x LTS, `reqwest`, `tokio-tungstenite`, `rusqlite`, `serde`, `thiserror`, `rquickjs`, crate YAML aktif) wajib memakai **rilis stable** yang masih aktif dirawat — tanpa versi `alpha`, `beta`, `rc`, `canary`, atau paket yang sudah diarsipkan.

---

## 3. Struktur Direktori Proyek

```text
/home/angg/Projects/Desktop/Kite/
├── AGENTS.md                         # Panduan kerja untuk AI agent
├── doc/
│   └── architecture_plan.md          # Dokumen spesifikasi & roadmap ini
├── package.json
├── vite.config.ts
├── svelte.config.js
├── tsconfig.json
├── index.html
├── src/                              # Frontend Svelte 5
│   ├── main.ts
│   ├── app.css                       # Tailwind CSS + design tokens (Dark/Light)
│   ├── lib/
│   │   ├── api/                      # Typed wrappers untuk Tauri invoke & Channel
│   │   ├── stores/                   # Svelte 5 rune stores (tabs, workspace, env, settings)
│   │   ├── types/                    # Shared TypeScript interfaces (sinkron dengan Rust)
│   │   ├── components/
│   │   │   ├── layout/               # Titlebar, Sidebar, TabBar, SplitPane, StatusBar
│   │   │   ├── editor/               # CodeMirror 6 wrapper (JSON/XML/HTML/JS/Raw)
│   │   │   ├── http/                 # URL bar, Params/Headers/Auth/Body/Script tabs, Response viewer
│   │   │   ├── sse/                  # SSE config (GET/POST), event stream list, filter, detail drawer
│   │   │   ├── ws/                   # WS connect bar, message composer, presets, stream log
│   │   │   ├── workspace/            # Collection tree, Environment/Secrets modal, Trust prompt
│   │   │   └── modals/               # Command Palette (Ctrl+K), Import/Export, Settings
│   └── App.svelte
└── src-tauri/                        # Rust Backend (Tauri v2)
    ├── Cargo.toml
    ├── tauri.conf.json
    ├── capabilities/default.json
    └── src/
        ├── main.rs
        ├── lib.rs                    # App setup, state registry, command registration
        ├── error.rs                  # Structured KiteError -> frontend serializable error
        ├── models/                   # Request, Response, Collection, Env, StreamEvent structs
        ├── engines/
        │   ├── http.rs               # reqwest client builder, proxy, cookies, timing, size guard
        │   ├── sse.rs                # Streaming HTTP -> SSE parser + auto-reconnect manager
        │   ├── ws.rs                 # tokio-tungstenite session manager (send/close/ping)
        │   ├── template.rs           # {{variable}} resolver + secret redaction helpers
        │   └── script.rs             # rquickjs sandbox (pre-request & post-response)
        ├── storage/
        │   ├── workspace.rs          # YAML loader/saver, folder scanner, .gitignore helper
        │   └── db.rs                 # SQLite (rusqlite) migrations, history, cookies, trust
        ├── importers/
        │   ├── curl.rs               # cURL parser & generator (+ JS fetch generator)
        │   ├── postman.rs            # Postman Collection v2.1 -> YAML
        │   └── openapi.rs            # OpenAPI 3.x -> YAML
        └── commands/                 # Thin Tauri #[tauri::command] handlers
```

---

## 4. Skema Data

### 4.1 Struktur Folder Workspace YAML (Git-Friendly)

```text
my-api-workspace/
├── kite.yaml                         # Metadata workspace & daftar environment
├── .gitignore                        # Otomatis mencakup .kite/secrets.*.yaml
├── .kite/
│   ├── secrets.dev.yaml              # DI-GITIGNORE: nilai secret environment dev
│   └── secrets.prod.yaml             # DI-GITIGNORE: nilai secret environment prod
├── environments/
│   ├── dev.yaml                      # Variabel publik (base_url, dll) + daftar key secret
│   └── prod.yaml
└── collections/
    ├── _folder.yaml                  # Urutan item kustom root collections (opsional)
    ├── auth/
    │   ├── _folder.yaml              # Urutan item kustom & metadata folder (opsional)
    │   └── login.yaml
    ├── chat/
    │   ├── stream-completion.yaml    # kind: sse (POST + JSON body)
    │   └── realtime-room.yaml        # kind: ws (WebSocket + presets)
    └── users/
        ├── list-users.yaml           # kind: http
        └── create-user.yaml
```

#### Contoh Request YAML (`http`, `sse`, `ws`)

```yaml
# collections/chat/stream-completion.yaml
version: 1
kind: sse                             # http | sse | ws
name: Stream Chat Completion
http:
  method: POST                        # Mendukung GET maupun POST untuk SSE
  url: "{{base_url}}/v1/chat/completions"
  headers:
    - key: Authorization
      value: "Bearer {{api_key}}"
      enabled: true
    - key: Content-Type
      value: application/json
      enabled: true
  body:
    type: json                        # none | json | raw | form_urlencoded | multipart | binary
    content: |
      {
        "model": "gpt-4o-mini",
        "stream": true,
        "messages": [{"role": "user", "content": "Hello"}]
      }
sse:
  auto_reconnect: true
  retry_ms: 3000
scripts:
  pre_request: |
    req.setHeader("X-Request-Id", crypto.uuid());
examples:                             # Opsional: contoh response tersimpan (Git-friendly, max 512 KB/body)
  - name: "200 OK - Success"
    status: 200
    status_text: OK
    content_type: application/json
    headers:
      - key: content-type
        value: application/json
    body: |
      {"ok": true}
    created_at_ms: 1734451200000
```

```yaml
# collections/chat/realtime-room.yaml
version: 1
kind: ws
name: Realtime Chat Room
ws:
  url: "{{ws_url}}/rooms/general"
  headers:
    - key: Authorization
      value: "Bearer {{api_key}}"
      enabled: true
  subprotocols:
    - chat.v1
  auto_reconnect: false
  presets:
    - name: Join Room
      format: json                    # text | json | binary_hex | binary_base64
      payload: |
        {"type": "join", "room": "general"}
    - name: Ping Payload
      format: text
      payload: "ping"
```

#### Contoh Environment Publik & Git-Safe Secrets

```yaml
# environments/dev.yaml (aman di-commit ke Git)
name: Development
variables:
  base_url: http://localhost:8080
  ws_url: ws://localhost:8080
secrets:                              # Hanya nama key yang di-commit; nilainya di .kite/secrets.dev.yaml
  - api_key
  - db_token
```

### 4.2 Skema SQLite Lokal

Disimpan di direktori data aplikasi OS (`app_data_dir/kite.db`):

| Tabel | Kegunaan |
| :--- | :--- |
| `history` | Riwayat eksekusi HTTP/SSE/WS (timestamp, kind, method, url, status, duration_ms, size_bytes, request_snapshot_json, response_meta_json) |
| `cookies` | Cookie jar lokal per domain/path/secure/http_only/expires |
| `trusted_workspaces` | Daftar path workspace yang telah disetujui user untuk menjalankan QuickJS scripts |
| `app_settings` | Pengaturan global (tema, proxy config, default timeout, SSL verify, recent workspaces, tab session restore) |

---

## 5. Kontrak Scripting Sandbox (QuickJS / `rquickjs`)

- **Isolasi**: Setiap eksekusi script membuat konteks QuickJS baru dengan batas ketat:
  - `memory_limit`: `16 MB`
  - `execution_timeout`: `5 detik` (melalui interrupt handler)
  - Tidak ada akses ke filesystem, shell, environment OS, atau socket langsung.
- **Workspace Trust**: Saat user membuka workspace lokal dari Git yang memiliki script untuk pertama kalinya, Kite menampilkan banner/dialog **Trust Workspace?** sebelum mengeksekusi script apa pun.
- **API Permukaan**:
  - `req`: `url`, `method`, `headers`, `body`, `setHeader(k, v)`, `removeHeader(k)`, `setQuery(k, v)`, `setBody(str)` (khusus pre-request)
  - `res`: `status`, `headers`, `body`, `json()`, `durationMs`, `sizeBytes` (khusus post-response)
  - `env`: `get(key)`, `set(key, value)`, `setSecret(key, value)` (mengubah nilai environment runtime/aktif)
  - `test(name, fn)` & `expect(actual)`: `.toBe()`, `.toEqual()`, `.toContain()`, `.toBeTruthy()`, `.toHaveStatus()`
  - `crypto`: `uuid()`, `sha256(str)`, `hmacSha256(key, data)`, `base64Encode(str)`, `base64Decode(str)`
  - `console.log(...)` -> ditangkap ke panel **Script Console** di UI.

---

## 6. Roadmap Implementasi (Milestones)

### Milestone 1 — Foundation, Protokol Inti & Storage *(Selesai)*
- [x] Scaffold proyek **Tauri v2 + Rust + Svelte 5 + TypeScript + Tailwind CSS + CodeMirror 6**.
- [x] **Rust Engines**:
  - **HTTP Engine**: semua method CRUD + custom, body (`JSON`, `Raw`, `x-www-form-urlencoded`, `multipart/form-data` + file upload, `Binary`), Auth (`Bearer`, `Basic`, `API Key`), timeout, SSL verify toggle, proxy support, large response guard (`>5 MB`), timing & size metrics.
  - **SSE Engine**: mendukung `GET` & `POST + Body + Headers`, parser `event`/`id`/`data`/`retry`, streaming real-time ke frontend via Tauri Channel, stop/reconnect (`Last-Event-ID`).
  - **WebSocket Engine**: `ws://`/`wss://`, custom handshake headers, subprotocol, kirim `Text`/`JSON`/`Binary`, ping/pong, session lifecycle management, streaming event ke frontend.
  - **Storage**: YAML Workspace loader/saver (folder & request files) + SQLite History store.
- [x] **UI Inti**:
  - Layout multi-tab, sidebar (Collections & History), split pane horizontal/vertikal, CodeMirror 6 editor/viewer, panel khusus HTTP / SSE / WebSocket, tema Dark/Light/System.
- [x] **Verifikasi M1**: Integration test di Rust terhadap local mock HTTP, SSE (`GET` & `POST`), dan WebSocket server; `cargo test`, `pnpm check`, `pnpm build`.

### Milestone 2 — Environments, Git-Safe Secrets, Cookies & WS Presets *(Selesai)*
- [x] Environment switcher + editor modal dengan pemisahan otomatis `environments/<env>.yaml` dan `.kite/secrets.<env>.yaml` (+ auto-update `.gitignore`).
- [x] Template resolver `{{variable}}` di URL, headers, query params, auth, body, SSE, dan WebSocket + visual highlight / tooltip nilai variable di editor.
- [x] Cookie Jar manager (SQLite) & per-request cookie inspection.
- [x] WebSocket saved message presets (tersimpan di file `.yaml`) + filter/search lanjutan di stream SSE & WS.

### Milestone 3 — QuickJS Scripting Sandbox & Assertions *(Selesai)*
- [x] Integrasi `rquickjs` di Rust lengkap dengan interrupt timeout, memory cap, dan API `req`, `res`, `env`, `test`, `expect`, `crypto`, `console`.
- [x] Mekanisme **Workspace Trust** (disimpan di SQLite).
- [x] UI tab **Scripts (Pre-request / Post-response)** dengan CodeMirror JS highlighting, hasil test pass/fail badges, dan Script Console output.

### Milestone 4 — Importers, Exporters, Command Palette & Polish *(Selesai)*
- [x] Paste cURL -> auto-populate tab request; Copy request sebagai **cURL** & **JS `fetch`** (dengan redaksi secret otomatis).
- [x] Importer **Postman Collection v2.1** & **OpenAPI 3.x** langsung ke struktur folder YAML Kite.
- [x] **Command Palette (`Ctrl+K`)** & keyboard shortcuts penuh (`Ctrl+Enter` kirim, `Ctrl+T` tab baru, `Ctrl+W` tutup tab, `Ctrl+S` simpan YAML, `Ctrl+Shift+I` import, `Ctrl+,` settings, `Ctrl+Tab`/`Ctrl+Shift+Tab` pindah tab).
- [x] Final performance profiling, bundle splitting (`vite.config.ts`), dan build verification lintas target.
