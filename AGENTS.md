# AGENTS.md — Panduan Pengembangan AI untuk Kite

Dokumen ini adalah panduan wajib bagi setiap AI coding agent yang berkontribusi pada repositori **Kite**.

Sebelum memulai implementasi fitur baru, selalu baca cetak biru lengkap di [`doc/architecture_plan.md`](doc/architecture_plan.md).

---

## 1. Gambaran Umum Proyek

**Kite** adalah aplikasi desktop API client yang **ringan, cepat, dan Git-friendly** untuk pengujian protokol **HTTP (CRUD penuh)**, **Server-Sent Events (SSE)**, dan **WebSocket (`ws://`/`wss://`)**.

- **Runtime**: Tauri v2 (Rust backend + OS WebView — tanpa Electron/Node runtime di produksi).
- **Frontend**: Svelte 5 (Runes) + TypeScript (strict) + Tailwind CSS + CodeMirror 6.
- **Storage**: Hybrid — File **YAML** lokal Git-friendly untuk Collections & Environments + **SQLite** lokal untuk History, Cookies, Workspace Trust, dan App Settings.
- **Scripting**: Embedded QuickJS di Rust (`rquickjs`) dengan sandbox ketat & Workspace Trust.

---

## 2. Prinsip Arsitektur & Batasan Wajib (Non-Negotiables)

1. **Semua Network I/O WAJIB di Rust (`src-tauri/`)**
   - **JANGAN** gunakan `fetch`, `EventSource`, atau `new WebSocket()` dari frontend Svelte/WebView untuk mengeksekusi request pengguna.
   - Alasan: menghindari CORS browser, mendukung custom headers di WebSocket handshake & SSE `POST`, kontrol timeout/TLS/proxy yang konsisten, serta proteksi ukuran response.
2. **Ringan & Hemat Memori (Performance Guardrails)**
   - **JANGAN** menambahkan Monaco Editor, Electron, atau library UI berat. Gunakan **CodeMirror 6** yang modular.
   - **Large Response Guard**: Response HTTP `> 5 MB` harus di-stream ke file sementara di Rust; kirim hanya metadata + preview awal (misal 256 KB) ke frontend dengan opsi *Save to File* / *Load Full*.
   - **Streaming Backpressure**: SSE dan WebSocket wajib mengirim event ke UI melalui **Tauri `Channel`** (bukan global `emit` yang menyebar ke seluruh window), dan frontend wajib menggunakan **bounded ring-buffer** + **virtualized list** agar tetap 60fps.
   - **Zero Orphan Tasks**: Setiap koneksi SSE/WebSocket aktif harus terdaftar di state Rust dengan mekanisme pembatalan bersih (`CancellationToken` / shutdown channel). Menutup tab atau klik Disconnect wajib menghentikan task Tokio terkait seketika.
3. **Git-Safe Secrets (Keamanan Data)**
   - Nilai secret **TIDAK BOLEH** ditulis ke `environments/<env>.yaml` atau file request YAML mana pun.
   - Daftar *nama key* secret boleh disimpan di `environments/<env>.yaml`, sedangkan *nilainya* wajib disimpan di `.kite/secrets.<env>.yaml`.
   - Saat inisialisasi atau penyimpanan workspace, pastikan `.gitignore` mencakup `.kite/secrets.*.yaml`.
   - Jangan mencatat nilai secret mentah di log error atau hasil export cURL/history tanpa redaksi/peringatan yang jelas.
4. **Keamanan QuickJS Sandbox**
   - Setiap eksekusi Pre-request / Post-response script wajib berjalan di konteks `rquickjs` baru dengan batas memori (`16 MB`) dan timeout (`5 detik` via interrupt handler).
   - **JANGAN** mengekspos akses filesystem, OS env, child process, atau raw network ke script.
   - **Workspace Trust**: Jangan pernah mengeksekusi script dari workspace yang belum terdaftar di tabel SQLite `trusted_workspaces`.
5. **Kebijakan Dependensi: Wajib LTS / Stable**
   - **Runtime**: Gunakan **Node.js LTS** (versi genap LTS, misal v24 LTS; hindari versi odd/current) dan **Rust `stable`** (bukan `nightly`/`beta`, tetapkan `rust-version`/MSRV di `Cargo.toml`).
   - **Zero Pre-Release**: **DILARANG** memakai versi `alpha`, `beta`, `rc`, `next`, `canary`, atau dependensi dari branch git mentah di `package.json` maupun `Cargo.toml`.
   - **Library Matang & Terawat**: Pilih library/crate rilis stable yang aktif dipelihara, mapan di ekosistem, dan berlisensi permisif (MIT/Apache-2.0) — hindari paket eksperimental atau yang sudah diarsipkan/unmaintained (misal untuk YAML di Rust, pilih crate YAML stable yang aktif terawat, bukan crate yang sudah archived tanpa alasan kuat).
   - **Reproducible Builds**: Wajib menjaga & commit `pnpm-lock.yaml` dan `Cargo.lock`, serta menjaga jumlah dependensi tetap ramping.

---

## 3. Konvensi Kode

### 3.1 Rust (`src-tauri/src/`)
- **Pemisahan Layer**:
  - `commands/`: Handler `#[tauri::command]` harus tipis (validasi argumen, panggil engine/storage, kembalikan `Result<T, KiteError>`).
  - `engines/`: Logika inti (`http.rs`, `sse.rs`, `ws.rs`, `template.rs`, `script.rs`) harus independen dari Tauri window/UI supaya mudah diuji langsung lewat `cargo test`.
  - `storage/`: Operasi YAML workspace (`workspace.rs`) dan SQLite (`db.rs`).
  - `importers/`: Parser & generator (`curl.rs`, `postman.rs`, `openapi.rs`).
  - `models/`: Struct serde yang jelas, konsisten, dan terdokumentasi.
- **Error Handling**:
  - Gunakan `KiteError` terstruktur (`thiserror` + `serde::Serialize`) agar frontend selalu menerima kode error & pesan yang ramah pengguna.
  - **Hindari `.unwrap()` dan `.expect()`** di jalur runtime (input user, network, file I/O, JSON/YAML parsing). Gunakan propagasi `?` atau penanganan error eksplisit.
- **HTTP/SSE/WS Crates**:
  - Gunakan `reqwest` (dengan `rustls-tls` agar lintas platform bersih & ringan), `tokio-tungstenite` (dengan `rustls`), `rusqlite` (dengan `bundled` bila perlu untuk portabilitas), `serde` + `serde_yml` (atau `serde_yaml` yang terawat), dan `rquickjs`.
  - SSE Engine wajib mendukung **semua HTTP method (termasuk `POST` + JSON Body + Custom Headers)** dan parsing spesifikasi SSE (`event:`, `id:`, `data:`, `retry:`, `Last-Event-ID`).

### 3.2 Frontend (`src/`)
- **Svelte 5 Runes Only**:
  - Gunakan `$state`, `$derived`, `$effect`, `$props`, dan `$bindable`.
  - **JANGAN** menulis sintaks Svelte 4 legacy (`export let`, `$:`, `createEventDispatcher`, `svelte/store` baru kecuali jika benar-benar dibutuhkan oleh integrasi eksternal).
- **Sinkronisasi Tipe**:
  - Setiap struct di `src-tauri/src/models/` yang melintasi IPC harus memiliki interface/type padanan yang identik di `src/lib/types/` dan dipanggil lewat wrapper terketik di `src/lib/api/`.
  - Gunakan `camelCase` untuk payload JSON/IPC (`#[serde(rename_all = "camelCase")]` di Rust) dan `snake_case` yang rapi untuk skema file YAML di disk.
- **UI & Aksesibilitas**:
  - Dukung tema **Dark / Light / System** sejak hari pertama menggunakan CSS variables / Tailwind tokens (hindari hardcoded hex warna yang merusak kontras di tema lain).
  - Prioritaskan workflow keyboard-first (`Ctrl+Enter` kirim, `Ctrl+S` simpan, `Ctrl+T` tab baru, `Ctrl+W` tutup tab, `Ctrl+K` Command Palette).

---

## 4. Urutan Milestone & Ruang Lingkup

Kerjakan secara inkremental sesuai urutan di `doc/architecture_plan.md`:

1. **Milestone 1 (Foundation & Core Protocols)**: Scaffold Tauri v2 + Svelte 5 + Tailwind + CodeMirror 6; HTTP CRUD Engine; SSE Engine (GET & POST); WebSocket Engine; YAML Workspace loader/saver; SQLite History; UI multi-tab & split pane.
2. **Milestone 2 (Environments, Secrets & Stream Ergonomics)**: Multi-environment `{{var}}` interpolasi, Git-Safe Secrets (`.kite/secrets.<env>.yaml`), Cookie Jar, WS saved presets, filter/search stream lanjutan.
3. **Milestone 3 (QuickJS Scripting & Trust)**: `rquickjs` Pre-request/Post-response sandbox (`req`, `res`, `env`, `test`, `expect`, `crypto`, `console`), Workspace Trust dialog & persistence, UI test results & console.
4. **Milestone 4 (Interoperability & Polish)**: Paste/Copy cURL & JS `fetch`, Import Postman v2.1 & OpenAPI 3.x, Command Palette (`Ctrl+K`), shortcut penuh, audit performa & ukuran bundle.

Jangan mencampur fitur Milestone berikutnya sebelum Milestone aktif lulus verifikasi, kecuali diminta eksplisit oleh pengguna.

---

## 5. Checklist Verifikasi Wajib

Sebelum menyatakan suatu tugas/PR selesai, jalankan dan pastikan seluruh pemeriksaan berikut lulus tanpa error:

### Backend (Rust)
```bash
cd src-tauri
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```
> **Catatan pengujian**: Untuk setiap perubahan di `engines/http.rs`, `engines/sse.rs`, `engines/ws.rs`, atau `engines/script.rs`, wajib sertakan unit/integration test lokal (misal menggunakan mock server Tokio di `127.0.0.1:0` tanpa ketergantungan internet).

### Frontend (Svelte 5 + TypeScript)
```bash
pnpm check
pnpm build
```

### Audit Dependensi (Saat Menambah/Mengubah Paket)
- Pastikan tidak ada versi pre-release (`alpha`, `beta`, `rc`, `next`, `canary`) di `package.json` dan `Cargo.toml`.
- Pastikan `pnpm-lock.yaml` dan `Cargo.lock` ikut terbarui secara konsisten.

### Integrasi Tauri (saat mengubah config/commands/capabilities)
```bash
pnpm tauri build --debug --no-bundle
```
*(atau `cargo check --manifest-path src-tauri/Cargo.toml` selama iterasi cepat)*

---

## 6. Aturan Perubahan & Dokumentasi

- Jika ada keputusan arsitektur baru (misal perubahan skema YAML, penambahan tabel SQLite, atau perubahan API QuickJS), **perbarui `doc/architecture_plan.md`** pada commit/sesi yang sama agar spesifikasi tidak pernah usang.
- Jangan memodifikasi file user di luar folder proyek tanpa izin eksplisit.
- Jaga agar setiap commit/perubahan tetap fokus, mudah di-review, dan terverifikasi.
