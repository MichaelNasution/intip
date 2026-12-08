# Intip

A small notch at the top of your Windows desktop. Leave it closed to see the time, hover to control your music, or scroll to a shelf where you can drop a file for later.

[Download for Windows x64](https://github.com/MichaelNasution/intip/releases/latest/download/Intip-win-x64.exe) · [Release notes](CHANGELOG.md) · [Contribute](CONTRIBUTING.md)

<picture>
  <source media="(prefers-reduced-motion: reduce)" srcset="docs/media/music.png">
  <img src="docs/media/tour.gif" width="560" alt="Intip tour: a compact clock, an expanded music player with lyrics, then a file shelf with a drop target.">
</picture>

Still screenshots: [Clock](docs/media/clock.png) · [Music & lyrics](docs/media/music.png) · [File Shelf](docs/media/shelf.png)

## Install

1. On **Windows 10 or 11 (64-bit)**, download **Intip-win-x64.exe** from the [latest release](https://github.com/MichaelNasution/intip/releases/latest). Choose the executable under **Assets**, not the source ZIP.
2. Move it to a folder where you want to keep it, then double-click it. There’s no installer and you don’t need Rust.
3. Look at the top of your screen for the notch. To open **Settings** or **Exit**, right-click the Intip icon in the system tray (it may be under **Show hidden icons**).

## Try it in a minute

| To… | Do this |
| --- | --- |
| Control a song | Start playback in a supported media app. Hover over the notch to expand it, then use the Music controls. |
| Keep a file handy | Drag a file from Explorer onto the notch. Drop it on **Shelf**; drag it out again when you need it. |
| See tasks beside notes | Scroll over the expanded notch to **To-do** and open **Notes** for the split view. It works with Sticky Notes or OneNote when available. |
| Change what you see | Open **Settings → Pages** to choose pages such as Calendar, Pomodoro or Water. |

**New in v1.4.1:** The closed notch can show the clock, Indonesia’s IHSG stock index, or both. Choose **Settings → General → Notch → Default view → Clock / IHSG / Both**. IHSG quotes need internet access and refresh about once a minute; they aren’t a real-time trading feed.

Intip is free and [MIT-licensed](LICENSE). You don’t need an account for the notch. Optional online integrations, such as Gemini chat, have their own key and usage requirements.

## Contribute

Found a bug? [Open an issue](https://github.com/MichaelNasution/intip/issues) with your Windows version and steps to reproduce it. For code or documentation changes, fork the repo and send a pull request to `main`. The [contribution guide](CONTRIBUTING.md) covers setup, tests and UI captures. The [documentation index](docs/README.md) shows where things live.
