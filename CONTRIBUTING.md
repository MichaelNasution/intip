# Contributing to Intip

Small fixes, documentation edits and bug reports are welcome. For a bug, [open an issue](https://github.com/MichaelNasution/intip/issues) with the steps, expected result and actual result. For a display issue, include your Windows version, monitor scale and a screenshot without personal information.

## Make a change

1. Fork the repository on GitHub. Clone **your fork** and create a branch:
   ```powershell
   git clone https://github.com/YOUR-USERNAME/intip.git
   cd intip
   git switch -c fix/short-description
   ```
2. Edit the relevant files. For a docs-only change, check the links and preview the Markdown; no Rust build is needed.
3. For app changes, use Windows x64, [stable Rust](https://rustup.rs/) and the Visual Studio C++ build tools with a Windows SDK for the MSVC toolchain. From the repository root:
   ```powershell
   cd app
   cargo test --locked
   cargo run --release --locked
   ```
4. For a UI change, attach a screenshot showing the result. For example, from `app/`, render the built-in To-do/Notes demo instead of sharing real notes:
   ```powershell
   cargo run --release --locked -- --screenshot "$env:TEMP\intip-notes.png" --state todo-notes
   ```
5. Push your branch to your fork and open a pull request against `main`. Describe what changed, how you checked it and anything you couldn’t test.

See the [repository map and engineering docs](docs/README.md) for component ownership and UI review guidance.
