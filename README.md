# Bakvo

**Bakvo** is a lightweight, cross-platform database backup and restore desktop application for **macOS, Linux, and Windows**, built with **Tauri 2**, **Rust**, **Preact**, and **TypeScript**.

Phase 1 supports **MongoDB** (`mongodump` / `mongorestore`) with OS Keychain credential storage, optional AES-256-GCM archive encryption, and production safety locks.

---

## Installation

### One-Line Installers (Recommended)

Installing via the platform scripts in [`setup/`](setup/) is the recommended way to install or update Bakvo on **macOS**, **Linux**, and **Windows**.

* **macOS:**
  * Install / Update:
    ```bash
    curl -fsSL https://raw.githubusercontent.com/sadid56/bakvo/main/setup/mac.sh | bash
    ```
  * Uninstall:
    ```bash
    curl -fsSL https://raw.githubusercontent.com/sadid56/bakvo/main/setup/mac.sh | bash -s -- --uninstall
    ```

* **Linux:**
  * Install / Update:
    ```bash
    curl -fsSL https://raw.githubusercontent.com/sadid56/bakvo/main/setup/linux.sh | bash
    ```
  * Uninstall:
    ```bash
    curl -fsSL https://raw.githubusercontent.com/sadid56/bakvo/main/setup/linux.sh | bash -s -- --uninstall
    ```

* **Windows (PowerShell):**
  * Install / Update:
    ```powershell
    irm https://raw.githubusercontent.com/sadid56/bakvo/main/setup/windows.ps1 | iex
    ```
  * Uninstall:
    ```powershell
    & ([scriptblock]::Create((irm https://raw.githubusercontent.com/sadid56/bakvo/main/setup/windows.ps1))) -Uninstall
    ```

### Manual Download (GitHub Releases)

Prebuilt installers for **macOS** (`.dmg`), **Windows 10/11** (`.exe` / `.msi`), and **Linux** (`.deb`, `.rpm`, `.AppImage`) are available on the [GitHub Releases](https://github.com/sadid56/bakvo/releases/latest) page.

---

## Prerequisites

Bakvo wraps the official MongoDB Database Tools (`mongodump` and `mongorestore`):

* **macOS:** `brew install mongodb/brew/mongodb-database-tools`
* **Windows:** `winget install MongoDB.DatabaseTools`
* **Linux:** Download from [MongoDB Database Tools](https://www.mongodb.com/try/download/database-tools)

If the binaries are installed in a non-standard directory, you can set custom paths in **Settings**.

---

## Features

- **OS Keychain Credential Storage:** Connection URIs are stored exclusively in the OS Keychain (`com.bakvo.app`) via `keyring` — never written to plain-text JSON.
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

## Run Bakvo Locally

### 1. Install Rust & Node Dependencies
```bash
pnpm install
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
