# Contributing to Intip

Thank you for helping improve **Intip**! This project is 100% free and open source under the MIT License. Contributions are accepted via Pull Requests to `main`.

## Workflow

1. **Fork** the repository and clone your fork:
   ```powershell
   git clone https://github.com/<your-username>/intip.git
   cd intip
   git checkout -b feat/your-feature-or-fix
   ```
2. **Test and build** inside `app/` (uses Rust stable and zero external crates beyond `windows = "0.58"`):
   ```powershell
   cd app
   cargo test
   cargo build --release
   ```
3. **Verify UI changes** cleanly: ensure `cargo test` passes with zero warnings and check affected screens with `--screenshot`.
4. **Open a Pull Request** describing what changed and why.

## Reporting Bugs

Please open a GitHub Issue including:
- Windows version (Windows 10 / 11) and display DPI/refresh rate setup
- Steps to reproduce
- Screenshots or recordings if visual/animation related
