<p align="center">
  <img src="packaging/macos/icon.svg" width="128" alt="tern icon: a white bird in flight on near-black">
</p>

<h1 align="center">tern</h1>

<p align="center">
  A fast, native SSH client for macOS, written in Rust on <a href="https://github.com/zed-industries/zed/tree/main/crates/gpui">GPUI</a>.<br>
  Built for 100–500+ server fleets — keyboard-first Connections Directory, Host Inspector, SFTP, splits, snippets, and zero-account encrypted Git sync.
<br>
  <a href="https://tern.carrot-soft.tech">Website: https://tern.carrot-soft.tech</a>
</p>

<p align="center">
  <a href="docs/screenshots/connections.jpg"><img src="docs/screenshots/demo.gif" alt="tern v0.3.0: Connections Directory and Host Inspector across 150 hosts, keyboard context menu, faceted ⌘K host picker, live SSH terminal with SFTP, and light appearance" width="900"></a>
</p>

<a id="install"></a>
```sh
brew install --cask your-moon/tern/tern
```

Or download the signed DMG from [Releases](https://github.com/your-moon/tern/releases).

## Why tern

tern replaces Termius and Tabby for managing large server fleets (saved hosts, faceted `⌘K`, SFTP, splits, snippets, port forwards, and encrypted sync) inside a single native Metal-rendered Rust process. One connected tab uses **76 MB** where Tabby takes **580 MB** ([measurement method & raw samples](docs/perf.md)).

Passwords come from your SSH key, from any password-manager command (`gopass show -o work/ssh/web-01`, `op read …`), or from tern's age-encrypted local vault. At a `sudo` or `sudo-rs` prompt, `⌘\` fills the password — only when you ask, never on its own.

Hosts, snippets, and settings sync to a private Git repository you own, encrypted on your Mac first. No account, no cloud vendor, no subscription.

## A closer look

| | |
| --- | --- |
| <img src="docs/screenshots/connections.jpg" alt="150-host Connections Directory with docked Host Inspector and pinned Active dock"><br>**Fleet Directory & Host Inspector**: virtualized `uniform_list` built for 100–500+ hosts, pinned `Active` dock, filtered group tabs, and a docked Host Inspector (`j`/`k` move, `↵` connect, `/` filter, `i` inspector, `c` copy SSH). | <img src="docs/screenshots/picker.jpg" alt="Faceted ⌘K command palette filtering #postgres and g:da"><br>**Faceted search (`⌘K`, `⇧⌘F`, `/`)**: combine fuzzy names with `@active`, `#tag`, and `g:group` tokens across the command palette, compact sidebar, and directory. |
| <img src="docs/screenshots/sftp.jpg" alt="Live SSH terminal running docker ps beside the virtualized SFTP side panel"><br>**Terminal & virtualized SFTP (`⇧⌘O`)**: browse remote folders beside your shell, middle-truncated filenames that preserve extensions (`.tar.gz`), drag-and-drop uploads, splits (`⌘D` / `⌘⇧D`), and broadcast mode. | <img src="docs/screenshots/context-menu.jpg" alt="Keyboard-navigable right-click context menu with shortcut keycaps"><br>**Keyboard-first menus**: context menus capture keyboard focus (`↑`/`↓`/`↵`/`Esc`) so keystrokes never leak into your remote shell, with right-aligned shortcut keycaps that teach every chord. |
| <img src="docs/screenshots/settings.jpg" alt="Settings Appearance with warm-neutral Dark mode and Contrast Standard / High"><br>**Warm-neutral craft & High Contrast**: neutral graphite dark and alabaster light palettes, `Standard | High` contrast mode with solid glass rims, searchable font pickers, and 725 bundled terminal themes. | <img src="docs/screenshots/light.jpg" alt="150-host Connections Directory in warm-neutral Light appearance"><br>**Light & Dark, edge to edge**: light, dark, or follow macOS; seven built-in public-domain artworks or any wallpaper, with WCAG-hardened text contrast. |

## Also in the box

- **Connections:** virtualized 500+ host directory & sidebar, groups and tags, one-time import from `~/.ssh/config`, ProxyJump chains, local/remote/SOCKS forwards, agent forwarding, and two-factor logins.
- **Staying connected:** automatic reconnect after a network drop, never after `exit`. A changed host key halts the connection and prints the exact `ssh-keygen -R` command for keys you trust.
- **Terminal:** tabs that reopen on launch, broadcast input to chosen tabs, `⌘`-click links (including OSC 8), `sudo` and `sudo-rs` password fill (`⌘\`), session logging, and a status line with latency.
- **Vault:** passwords and SSH keys in an age-encrypted file that unlocks with a PIN or macOS Keychain and locks when idle. Synced password commands require one-time approval per Mac.
- **Sync:** runs automatically, merges per host when multiple Macs edit concurrently, and prompts only on genuine conflicts.

Every global shortcut can be rebound in Settings → Shortcuts. The full macOS, Windows, and Linux shortcut table — including Connections Directory navigation — is in [docs/keyboard.md](docs/keyboard.md).

## Security

- Host keys are verified against `~/.ssh/known_hosts`. A changed key refuses the connection.
- Secrets live in the local vault (`age`, `scrypt`) or your own password manager. They are never logged and never typed into a terminal unless you press `⌘\`.
- Sync payloads are encrypted before leaving your Mac. The Git repository holds `.age` blobs and a plain `tern-meta.json` (hash and timestamp only).
- Losing a Mac doesn't lose your setup: see [docs/recovery.md](docs/recovery.md). Report vulnerabilities privately per [SECURITY.md](SECURITY.md).

## Other platforms and building

Windows and Linux builds are published on [Releases](https://github.com/your-moon/tern/releases) as previews: they pass CI on every release and reports are welcome. To build from source, see [docs/building.md](docs/building.md). To contribute, read [CONTRIBUTING.md](CONTRIBUTING.md) and [CRAFT.md](CRAFT.md).

## Feedback

tern is at `v0.3.0` and used daily. If it's missing something you rely on in Termius, or if something feels off, [open an issue](https://github.com/your-moon/tern/issues). Small fixes are welcome too — see [`good first issue`](https://github.com/your-moon/tern/labels/good%20first%20issue).

## Credits

tern adapts code from well-maintained open-source projects ([NOTICE.md](NOTICE.md)): [zeron](https://github.com/zeronsh/zeron)'s GPUI foundation (MIT), [russh](https://github.com/Eugeny/russh) (Apache-2.0), [alacritty_terminal](https://github.com/alacritty/alacritty) (Apache-2.0), and Zed's GPUI. Icons are Solar by 480 Design (CC BY 4.0), fonts are Geist (OFL), terminal themes come from [iTerm2-Color-Schemes](https://github.com/mbadolato/iTerm2-Color-Schemes), and wallpapers come from [The Met Open Access](https://www.metmuseum.org/about-the-met/policies-and-documents/open-access) (CC0).

## License

[GPL-3.0](LICENSE).
