# Project Context Rules

## Scope
This is a Tauri 2 desktop messenger using a vanilla HTML/CSS/JavaScript frontend and a Rust backend with SQLite.

## Read these files first
Only inspect these files by default when working on application behavior:

- `src/index.html` - frontend markup
- `src/main.js` - frontend behavior and Tauri command calls
- `src/styles.css` - frontend styling
- `src-tauri/src/lib.rs` - Tauri commands and application setup
- `src-tauri/src/db.rs` - message model and SQLite persistence
- `src-tauri/src/main.rs` - Rust entry point
- `src-tauri/Cargo.toml` - Rust dependencies
- `src-tauri/tauri.conf.json` - Tauri build and window configuration
- `src-tauri/capabilities/default.json` - Tauri permissions
- `package.json` - frontend/Tauri scripts

## Inspect only when relevant
Read these files only if the task specifically concerns them:

- `README.md` - documentation
- `shell.nix` - Nix development environment
- `package-lock.json` - dependency lockfile
- `src-tauri/build.rs` - Tauri build setup
- `.vscode/extensions.json` - editor recommendations
- `.gitignore` and `src-tauri/.gitignore` - ignored files
- `src/assets/*` - static assets
- `src-tauri/icons/*` - application icons

## Do not inspect by default
Do not scan generated, binary, cached, or unrelated files unless explicitly requested:

- `.continue/config.yaml` - may contain API keys or other secrets
- `src-tauri/Cargo.lock`
- `src-tauri/gen/*`
- `src-tauri/icons/*`
- `src/assets/*`
- `.git/*`
- build output, caches, and dependency directories

## Working rules
- Start with the smallest relevant set of files; do not scan the whole repository automatically.
- Before changing a file, read only that file and its directly related files.
- Treat `src-tauri/src/db.rs` as local persistence only; it is not network message delivery.
- Do not assume encryption, authentication, or peer-to-peer transport exists unless implemented in the core files.
- Never print, quote, or expose secrets from configuration files.
- If a task requires a file outside the core list, explain why before inspecting it.
