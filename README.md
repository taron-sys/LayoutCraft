<div align="center">

<img src="rust/resources/layoutcraft.svg" alt="" width="96" height="96">

# LayoutCraft

**A free, open-source diagram editor built for Visio compatibility — with a way out to open formats.**<br>
Opens current and older Visio drawings and stencils, saves Visio-compatible `.vsdx`, and works with draw.io,
Excalidraw and SVG. For Windows, macOS and Linux.

[**Download**](https://github.com/taron-sys/LayoutCraft/releases) ·
[Features](docs/48-features.md) ·
[Documentation](docs/README.md) ·
[Report a problem](https://github.com/taron-sys/LayoutCraft/issues)

</div>

<img width="2486" height="1680" alt="image" src="https://github.com/user-attachments/assets/dc388ed4-1241-4ef2-b548-d46f48f8a2ee" />


*Example for stencil fidelity on LayoutCraft 0.1.5*

> **Early preview.** LayoutCraft is young. Some drawings will not look or behave exactly as they did in the program that made
> them, so keep a copy of important files. See [known gaps](docs/07-known-gaps.md).

## Why LayoutCraft

- **Visio compatibility, as close as the formats allow.** Open current Visio drawings and templates, and older `.vsd` and
  `.vdx` files (converted, with a note on what changed); save a Visio-compatible `.vsdx`. Open the stencils you already
  have — `.vssx`, and older `.vss` and `.vsx` files — so the stencil library you have built up comes with you.
- **Not only Visio.** SVG, draw.io and Excalidraw open and save beside Visio, so a drawing can move between tools instead
  of being tied to one format. That is the point of the cross-format work.
- **The aim.** To be the Visio alternative that has been missing: Visio-compatible editing and stencil use, with open
  formats at its side, on Windows, macOS and Linux. LayoutCraft is not there yet; the progress below and the
  [known gaps](docs/07-known-gaps.md) say what is still missing.

## How far along is it?

**Good enough for everyday diagrams. Not yet a full replacement.**

| | | |
| --- | --- | ---: |
| **On the way to version 1.0** | `██████████████░░░░░░` | 70 % |
| Opening your Visio drawings so they look right | `█████████████████░░░` | 85 % |
| Saving without losing what you did not change | `█████████████████░░░` | 85 % |
| Everyday commands in the desktop app | `████████████████░░░░` | 81 % |
| All the commands you know from Visio | `███████████░░░░░░░░░` | 54 % |
| Older Visio files (`.vsd`, `.vdx`) | `████████████░░░░░░░░` | 60 % |
| Export (PDF, SVG, DXF, draw.io, Excalidraw, web page) | `█████████████████░░░` | 85 % |

<sub>Progress estimates from 6 December 2026; this is version 0.2.0. The two command rows are counted from the
[comparison table](docs/43-ui-parity.md) (a command that is only partly there counts half); the other rows are the maintainers'
estimates. What is still missing is listed under [known gaps](docs/07-known-gaps.md).</sub>

## What you can do with it

- **Open your Visio work:** current and older Visio drawings, templates and stencils, with their look as close as the
  formats allow.
- **Edit them:** draw shapes, connect them with lines that stay attached, add text, arrange pages and layers.
- **Bring your stencils:** place shapes from the built-in set, from `.vssx` stencils, from older `.vss` and `.vsx` stencil
  files, and from My Shapes — the wider your stencil library, the more of it you can use.
- **Work beyond Visio:** open and save draw.io and Excalidraw files, and bring SVG in as a picture or as editable shapes.
- **Check your work:** find loose connectors and overlapping shapes, compare two files, list the data on your shapes.
- **Share the result:** save as `.vsdx`, or export to PDF, SVG, DXF, draw.io, Excalidraw or a web page.
- **Ask an AI assistant:** let an assistant that supports [MCP](https://modelcontextprotocol.io) create and change drawings for you.

Your files are opened and saved on your own computer. The editor does not upload your drawings.

## Download

Get the latest build from the [**Releases page**](https://github.com/taron-sys/LayoutCraft/releases) (open **Assets** under
the newest version).

| Your system | Pick the file ending in |
| --- | --- |
| Windows (most PCs) | `windows-x64.msi` to install, or `windows-x64-portable.zip` to run without installing |
| Windows on ARM | `windows-arm64.msi` or `windows-arm64-portable.zip` |
| macOS (Apple silicon and Intel) | `macos-universal.dmg` |
| Debian, Ubuntu | `linux-x86_64.deb` |
| Fedora, openSUSE, RHEL | `linux-x86_64.rpm` |
| Other Linux | `x86_64.AppImage` or `linux-x86_64.tar.gz` |

For Linux on ARM, pick the matching `aarch64` file.

### The first start

The downloads are not code-signed yet, so your system will warn you:

- **Windows:** on "Windows protected your PC", choose **More info**, then **Run anyway**.
- **macOS:** Control-click (right-click) the app, choose **Open**, then confirm.
- **Linux:** an AppImage must be made executable first (`chmod +x` and the file name). Install `.deb` and `.rpm` files with your
  package manager. The AppImage can update itself with [AppImageUpdate](https://github.com/AppImageCommunity/AppImageUpdate) (from the release
  after 0.1.5).

## Supported files

| Format | Open | Save or export |
| --- | :---: | :---: |
| Visio drawings and templates (`.vsdx`, `.vstx`, `.vsdm`, `.vstm`) | Yes | `.vsdx` |
| Older Visio files, 2000 and later (`.vsd`, `.vdx` and their template forms) | Yes, converted | as `.vsdx` |
| Stencils: `.vssx`, and older `.vss` / `.vsx` (converted) | In the Shapes pane | `.vssx` |
| draw.io (`.drawio`), Excalidraw (`.excalidraw`) | Yes | Yes |
| SVG (`.svg`) | As a picture or as editable shapes | Yes |
| PDF, DXF, web page (`.html`) | | Yes |

Converting an older file leaves some things behind, and the app tells you what to check. Visio 5 and earlier files cannot be
opened. [Details](docs/47-legacy-formats.md).

## Use it with an AI assistant

LayoutCraft includes a small local server that lets an AI assistant (for example Claude) work with your drawings. In the app,
open **Help > AI assistant (MCP)** to get the settings to paste into your assistant. The assistant can only read and write files
in the folder you choose, so choose it with care. What the assistant reads
from your drawings is handled by that assistant's provider. [Setup guide](docs/32-mcp.md).

## Help and feedback

- Keyboard shortcuts: **Help > Keyboard shortcuts** in the app.
- Found a bug, or a file that looks wrong? [Open an issue](https://github.com/taron-sys/LayoutCraft/issues). Do not attach files
  that are private or that you may not share.
- Security problems: report them privately, as described in [SECURITY.md](SECURITY.md).

## For developers

LayoutCraft is written in Rust.

| | |
| --- | --- |
| [Building and testing](docs/49-building.md) | Build the app, the AI assistant server and the browser version |
| [Contributing](CONTRIBUTING.md) | Read this and [AGENTS.md](AGENTS.md) before you send a change |
| [Documentation](docs/README.md) | Architecture, file formats and design notes |
| [Provenance](PROVENANCE.md) | What the project claims about its sources |

## Licence

MIT OR Apache-2.0, at your option: [LICENSE-MIT](LICENSE-MIT), [LICENSE-APACHE](LICENSE-APACHE) (see also [LICENSE](LICENSE)).
Third-party components and their licences are listed in [THIRD-PARTY-NOTICES.txt](THIRD-PARTY-NOTICES.txt).

<sub>Microsoft and Visio are trademarks of Microsoft Corporation. LayoutCraft is not affiliated with or endorsed by Microsoft.
"Visio" and ".vsdx" are used only to say which file format LayoutCraft is compatible with.</sub>
