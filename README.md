# Kite

**Kite** adalah aplikasi desktop API client yang **ringan, cepat, dan Git-friendly** untuk pengujian protokol **HTTP (CRUD penuh)**, **Server-Sent Events (SSE)**, dan **WebSocket (`ws://` / `wss://`)** — dibangun dengan **Tauri v2 (Rust)** dan **Svelte 5**.

Tanpa beban Electron atau Node.js runtime di produksi, seluruh network I/O, parsing stream, penyimpanan, dan eksekusi script berjalan native di Rust, sementara antarmuka menggunakan OS WebView dengan **CodeMirror 6**.

---

## Fitur Utama

### Protokol & Jaringan
- **HTTP Lengkap**: Mendukung `GET`, `POST`, `PUT`, `PATCH`, `DELETE`, `HEAD`, `OPTIONS`, dan custom method; body `JSON`, `Raw`, `x-www-form-urlencoded`, `multipart/form-data` (termasuk upload file), dan `Binary`; autentikasi `Bearer`, `Basic`, dan `API Key`; custom timeout, toggle verifikasi SSL/TLS, dan HTTP(S) proxy.
- **Large Response Guard**: Response HTTP `> 5 MB` di-stream ke file sementara di Rust dan hanya menampilkan preview aman di editor dengan opsi *Save to File* atau *Load Full*.
- **Response Examples**: Simpan contoh response langsung ke file YAML request (Git-friendly) untuk dokumentasi dan referensi tim.
- **Server-Sent Events (SSE)**: Mendukung `GET` maupun `POST` dengan body & custom headers (ideal untuk AI/LLM streaming dan MCP), parsing penuh (`event`, `id`, `data`, `retry`), auto-reconnect (`Last-Event-ID`), serta live filter/search dengan virtualized stream list.
- **WebSocket (`ws://` / `wss://`)**: Custom handshake headers, subprotocols, pengiriman payload `Text`, `JSON`, dan `Binary` (Hex / Base64), saved message presets di YAML, ping/pong, filter arah pesan (`Sent` / `Received`), dan auto-reconnect.
- **Cookie Jar & History**: Cookie jar lokal (per domain/path/secure/httpOnly/expires) dan riwayat eksekusi HTTP/SSE/WS tersimpan di SQLite lokal.

### Git-Friendly Workspace & Git-Safe Secrets
- **Penyimpanan Hybrid**: Collections dan Environments disimpan sebagai file **YAML** lokal yang rapi dan mudah di-diff di Git; History, Cookies, Workspace Trust, dan App Settings disimpan di **SQLite** lokal.
- **Multi-Environment & Interpolasi `{{var}}`**: Variabel environment dapat digunakan di URL, headers, query params, auth, body, SSE, maupun WebSocket dengan highlight dan preview nilai langsung di editor.
- **Git-Safe Secrets**: Nama key secret dicatat di `environments/<env>.yaml`, sementara nilainya dipisahkan otomatis ke `.kite/secrets.<env>.yaml` yang ditambahkan ke `.gitignore`.

### QuickJS Scripting & Testing Sandbox
- **Pre-request & Post-response Scripts**: Dijalankan di embedded QuickJS (`rquickjs`) di Rust dengan isolasi ketat (batas memori `16 MB`, timeout `5 detik`, tanpa akses filesystem/OS/shell/socket).
- **Workspace Trust**: Script dari workspace baru diblokir secara default hingga disetujui secara eksplisit oleh pengguna.
- **Built-in API**: `req`, `res`, `env`, `test(name, fn)`, `expect(actual)`, `crypto` (`uuid`, `sha256`, `hmacSha256`, `base64Encode`/`Decode`), dan `console.log` yang tampil di panel Script Console.

### Interoperabilitas & Ergonomi
- **Import & Export**: Paste cURL untuk membuat request secara otomatis, Copy request sebagai **cURL** atau **JavaScript `fetch`** (dengan redaksi secret otomatis), serta import **Postman Collection v2.1** dan **OpenAPI 3.x** langsung ke struktur folder YAML Kite.
- **Antarmuka Keyboard-First**: Multi-tab request, split pane horizontal/vertikal, Command Palette (`Ctrl+K`), tema **Dark / Light / System**, dan penyesuaian ukuran font.

---

## Tech Stack

| Layer | Teknologi |
| :--- | :--- |
| **Desktop Runtime** | Tauri v2 (Rust + OS WebView) |
| **Frontend** | Svelte 5 (Runes), TypeScript, Tailwind CSS v4, CodeMirror 6, Lucide Icons |
| **HTTP / SSE / WS** | `reqwest` (`rustls`), `tokio`, `tokio-tungstenite` (`rustls`) |
| **Storage** | YAML (`serde_yaml_ng`) + SQLite (`rusqlite` bundled) |
| **Scripting** | Embedded QuickJS (`rquickjs`) |

---

## Struktur Workspace YAML

```text
my-api-workspace/
├── kite.yaml                      # Metadata workspace & daftar environment
├── .gitignore                     # Otomatis menyertakan .kite/secrets.*.yaml
├── .kite/
│   ├── secrets.dev.yaml           # DI-GITIGNORE: nilai secret lokal
│   └── secrets.prod.yaml
├── environments/
│   ├── dev.yaml                   # Variabel publik + daftar key secret
│   └── prod.yaml
└── collections/
    ├── _folder.yaml               # Urutan item kustom (opsional)
    ├── auth/
    │   └── login.yaml             # kind: http
    └── chat/
        ├── stream-completion.yaml # kind: sse (GET atau POST)
        └── realtime-room.yaml     # kind: ws (+ message presets)
```

---

## Prasyarat

- **Node.js LTS** (disarankan v24 LTS) & **pnpm**
- **Rust `stable`** (MSRV `1.94`)
- **Dependensi sistem Tauri v2** sesuai OS:
  - **Linux**: `webkit2gtk-4.1`, `libgtk-3`, `libayatana-appindicator` / `librsvg`, `pkg-config`, `openssl` / `build-essential` (lihat [panduan prasyarat Tauri v2](https://v2.tauri.app/start/prerequisites/)).
  - **macOS**: Xcode Command Line Tools.
  - **Windows**: Microsoft C++ Build Tools & WebView2.

---

## Memulai (Development)

1. **Install dependensi frontend:**
   ```bash
   pnpm install
   ```

2. **Jalankan aplikasi dalam mode development:**
   ```bash
   pnpm tauri dev
   ```

3. **Build aplikasi produksi:**
   ```bash
   pnpm tauri build
   ```
   Untuk build debug cepat tanpa bundling installer:
   ```bash
   pnpm tauri build --debug --no-bundle
   ```

---

## Verifikasi & Pengujian

### Backend (Rust)
```bash
cd src-tauri
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

### Frontend (Svelte 5 + TypeScript)
```bash
pnpm check
pnpm build
```

---

## Pintasan Keyboard

| Pintasan | Aksi |
| :--- | :--- |
| `Ctrl+K` / `Cmd+K` | Buka / tutup Command Palette |
| `Ctrl+Enter` / `Cmd+Enter` | Kirim request HTTP / Connect-Disconnect SSE / Kirim pesan atau Connect WS |
| `Ctrl+S` / `Cmd+S` | Simpan tab aktif ke file YAML |
| `Ctrl+T` / `Cmd+T` | Buka tab HTTP baru |
| `Ctrl+W` / `Cmd+W` | Tutup tab aktif |
| `Ctrl+Tab` / `Ctrl+Shift+Tab` | Pindah ke tab berikutnya / sebelumnya |
| `Ctrl+B` / `Cmd+B` | Toggle sidebar |
| `Ctrl+Shift+I` / `Cmd+Shift+I` | Buka modal Import (cURL / Postman / OpenAPI) |
| `Ctrl+,` / `Cmd+,` | Buka Settings |
| `Ctrl+=` / `Ctrl+-` / `Ctrl+0` | Perbesar / perkecil / reset ukuran font |

---

## Struktur Repositori

```text
Kite/
├── src/                  # Frontend Svelte 5 + TypeScript + CodeMirror 6
│   ├── lib/api/          # Typed wrappers untuk Tauri invoke & Channel
│   ├── lib/components/   # Komponen UI (HTTP, SSE, WS, Layout, Modals, Editor)
│   ├── lib/stores/       # Svelte 5 rune stores
│   └── lib/types/        # Interface TypeScript (sinkron dengan Rust models)
├── src-tauri/            # Backend Rust (Tauri v2)
│   └── src/
│       ├── commands/     # Tauri #[tauri::command] handlers
│       ├── engines/      # HTTP, SSE, WebSocket, Template, Cookies, QuickJS Script
│       ├── importers/    # Parser & generator cURL, Postman v2.1, OpenAPI 3.x
│       ├── models/       # Struct data serde
│       └── storage/      # YAML workspace & SQLite database
├── doc/
│   └── architecture_plan.md
└── AGENTS.md
```

---

## Dokumentasi Terkait

- [Arsitektur & Spesifikasi Lengkap](doc/architecture_plan.md)
- [Panduan Pengembangan & Konvensi](AGENTS.md)
