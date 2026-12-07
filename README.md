# HyperVault

**HyperVault** is a lightweight, cross-platform database backup and restore desktop application for **macOS, Linux, and Windows**, built with **Tauri 2**, **Rust**, **Preact**, and **TypeScript**.

Phase 1 supports **MongoDB** (`mongodump` / `mongorestore`) with OS Keychain credential storage, optional AES-256-GCM archive encryption, and production safety locks.

---

## Installation

### One-Line Installers (Recommended)

Installing via the platform scripts in [`setup/`](setup/) is the recommended way to install or update HyperVault on **macOS**, **Linux**, and **Windows**.

* **macOS:**
  * Install / Update:
    ```bash
    curl -fsSL https://raw.githubusercontent.com/sadid56/HyperVault/main/setup/mac.sh | bash
    ```
  * Uninstall:
    ```bash
    curl -fsSL https://raw.githubusercontent.com/sadid56/HyperVault/main/setup/mac.sh | bash -s -- --uninstall
    ```

* **Linux:**
  * Install / Update:
    ```bash
    curl -fsSL https://raw.githubusercontent.com/sadid56/HyperVault/main/setup/linux.sh | bash
    ```
  * Uninstall:
    ```bash
    curl -fsSL https://raw.githubusercontent.com/sadid56/HyperVault/main/setup/linux.sh | bash -s -- --uninstall
    ```

* **Windows (PowerShell):**
  * Install / Update:
    ```powershell
    irm https://raw.githubusercontent.com/sadid56/HyperVault/main/setup/windows.ps1 | iex
    ```
  * Uninstall:
    ```powershell
    & ([scriptblock]::Create((irm https://raw.githubusercontent.com/sadid56/HyperVault/main/setup/windows.ps1))) -Uninstall
    ```

### Manual Download (GitHub Releases)

Prebuilt installers for **macOS** (`.dmg`), **Windows 10/11** (`.exe` / `.msi`), and **Linux** (`.deb`, `.rpm`, `.AppImage`) are available on the [GitHub Releases](https://github.com/sadid56/HyperVault/releases/latest) page.

---

## Built-in MongoDB Tools (Zero Setup)

HyperVault bundles the official MongoDB Database Tools (`mongodump` and `mongorestore` `100.16.0`) directly inside the desktop application, so end users do **not** need to install MongoDB or CLI tools separately.

You can still override custom binary paths in **Settings** if desired.

---

## Features

- **OS Keychain Credential Storage:** Connection URIs are stored exclusively in the OS Keychain (`com.hypervault.app`) via `keyring` — never written to plain-text JSON.
- **Connection Profiles:** Manage Local (Green), Staging (Amber), and Production (Red) profiles with one-click connection testing.
- **Full Database Backup:** Streams `mongodump` output in real time with `secondaryPreferred`, `--gzip`, process cancellation, credential redaction, and optional **Argon2id + AES-256-GCM** (`.gz.enc`) encryption.
- **Safe Database Restore:** Streams `mongorestore` logs, supports `--drop` and `.gz.enc` decryption, and enforces a **Production Safety Lock** requiring exact profile name (or `RESTORE`) confirmation.
- **Backup History:** Scans your configured backup folder for `.gz` and `.gz.enc` archives with quick **Restore**, **Reveal in Finder / Explorer**, and **Delete** actions.
- **Auto-Updater:** Checks GitHub Releases (with signed in-app Tauri updater support when `TAURI_SIGNING_PUBLIC_KEY` is configured).

---

## Tech Stack

- **Desktop Shell & Backend:** Tauri v2, Rust, Tokio, Keyring, `aes-gcm`, `argon2`
- **Frontend:** Preact, TypeScript, Vite, React Router DOM, Zustand, CSS Modules (`src/styles/`)
- **CI/CD:** GitHub Actions (`release.yml`) for macOS Universal, Linux, and Windows builds

---

## Run HyperVault Locally

### 1. Install Dependencies & Fetch Bundled MongoDB Tools
```bash
pnpm install
pnpm prepare:tools
```

### 2. Development & Build Commands
```bash
# Run desktop app in development mode
pnpm tauri dev

# Build production desktop installers
pnpm tauri build

# Frontend type-check and bundle check
pnpm build

# ESLint check
pnpm lint

# Run backend Rust test suite
cargo test --manifest-path src-tauri/Cargo.toml
```

---

## License

MIT
