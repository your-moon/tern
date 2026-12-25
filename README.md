<p align="center">
  <img src="packaging/macos/icon.svg" width="128" alt="tern icon: a white bird in flight on near-black">
</p>

<h1 align="center">tern</h1>

<p align="center">
  A native SSH client for macOS, written in Rust on <a href="https://github.com/zed-industries/zed/tree/main/crates/gpui">GPUI</a>.<br>
  Saved hosts, SFTP, splits and snippets, with passwords from your own password manager.
<br>
  <a href="https://tern.carrot-soft.tech">Website: https://tern.carrot-soft.tech</a>
</p>

<p align="center">
  <a href="docs/screenshots/connections.jpg"><img src="docs/screenshots/demo.gif" alt="The Connections overview, host picker, and an SSH session running htop and docker ps" width="900"></a>
</p>

```sh
brew install --cask your-moon/tern/tern
```

Or download the DMG from [Releases](https://github.com/your-moon/tern/releases). It is signed and notarised, so it opens without a warning.

## Why tern

tern does what Termius and Tabby do for a list of servers (saved hosts, ⌘K to any of them, SFTP, splits, snippets and port forwards), but as one small native process. One connected tab takes 76 MB where Tabby takes 580 MB ([how I measured it](docs/perf.md)).

Passwords come from your SSH key, from a password-manager command such as `gopass show -o work/ssh/web-01`, or from tern's age-encrypted vault. At a `sudo` prompt, ⌘\\ types the password. It never types one on its own.

Hosts, snippets and settings sync to a private Git repository you own, encrypted on your Mac first. No account, no subscription.

## A closer look

| | |
| --- | --- |
| <img src="docs/screenshots/docker.jpg" alt="sudo docker ps with the sudo password filled by ⌘\"><br>**⌘\\ fills `sudo`**: the password comes from your password manager, typed only when you ask and only at a password prompt. | <img src="docs/screenshots/snippets.jpg" alt="The snippets picker filtering docker commands"><br>**Snippets (⇧⌘S)**: saved commands. ↵ marks the ones that run when picked; the rest are typed for you to finish. |
| <img src="docs/screenshots/split.jpg" alt="Two panes side by side with find in scrollback"><br>**Splits and find**: ⌘D and ⌘⇧D split a tab; ⌘F searches the scrollback. | <img src="docs/screenshots/sftp.jpg" alt="The SFTP side panel listing a remote home folder"><br>**Files (⇧⌘O)**: browse the remote side over SFTP; download, or drop files to upload. |
| <img src="docs/screenshots/settings.jpg" alt="Settings, Appearance, with the wallpaper gallery"><br>**Wallpapers and fonts**: seven public-domain artworks built in, or any image; light, dark or follow macOS; any monospace font. | <img src="docs/screenshots/light.jpg" alt="A terminal connected to web-01 in light appearance"><br>**Light and dark**: the window takes its colours from the wallpaper, and body text stays at least 4.5:1 against it. |

## Also in the box

- **Connections:** scalable directory for 100–500+ hosts with a docked Host Inspector, pinned Active dock, groups and tags, faceted `@active` / `#tag` / `g:group` search across `⌘K`, sidebar, and directory, one-time import from `~/.ssh/config`, ProxyJump chains, local/remote/SOCKS forwards, agent forwarding, and two-factor logins.
- **Staying connected:** automatic reconnect after a network drop, but never after you type `exit`. A changed host key stops the connection and shows the exact `ssh-keygen -R` line to fix one you trust.
- **Terminal:** tabs that reopen on launch, broadcast input to chosen tabs, `⌘`-click links (including OSC 8), `sudo` and `sudo-rs` password fill (`⌘\`), session logging, and a status line with latency.
- **Appearance & accessibility:** warm-neutral light and dark palettes, High Contrast mode (`Settings → Appearance → Contrast`), Reduce Motion support, and 725 bundled terminal colour schemes.
- **Vault:** passwords and SSH keys in an age-encrypted file that unlocks with a PIN or the Keychain and locks when you're idle. A password command that arrives through sync must be approved once on each Mac.
- **Sync:** runs on its own, merges per host when both Macs changed, and only asks about a real conflict.

Every shortcut can be rebound in Settings. The full list, with the Windows and Linux keys, is in [docs/keyboard.md](docs/keyboard.md).

## Security

- Host keys are checked against `~/.ssh/known_hosts`. A changed key refuses the connection.
- Secrets live in the vault (age, scrypt) or in your password manager. They are never written to logs, and never typed into the terminal unless you press ⌘\\.
- Sync data is encrypted before it leaves your Mac. The repository sees `.age` files and a plain `tern-meta.json` (hash and time, nothing else).
- Losing a Mac doesn't lose your setup: see [docs/recovery.md](docs/recovery.md). Report vulnerabilities privately, as described in [SECURITY.md](SECURITY.md).

## Other platforms and building

Windows and Linux builds are on the [Releases](https://github.com/your-moon/tern/releases) page as a preview: they pass CI but haven't been run on a real desktop yet, so reports are welcome. To build tern yourself on any platform, see [docs/building.md](docs/building.md). To contribute, start with [CONTRIBUTING.md](CONTRIBUTING.md).

## Feedback

tern is young (0.3.0), and I use it every day. If it's missing the one thing that keeps you on Termius, or something breaks, [open an issue](https://github.com/your-moon/tern/issues). I read all of them. Small fixes are very welcome too: the issues labelled [`good first issue`](https://github.com/your-moon/tern/labels/good%20first%20issue) are a good place to start.

## Credits

tern copies and adapts code from well-maintained projects rather than reinventing it, and each copied file names its origin ([NOTICE.md](NOTICE.md)): [zeron](https://github.com/zeronsh/zeron)'s UI (MIT), [russh](https://github.com/Eugeny/russh) (Apache-2.0), [alacritty_terminal](https://github.com/alacritty/alacritty) (Apache-2.0) and Zed's GPUI. Icons are Solar by 480 Design (CC BY 4.0), fonts are Geist (OFL), terminal themes come from [iTerm2-Color-Schemes](https://github.com/mbadolato/iTerm2-Color-Schemes), and the wallpapers are from [The Met Open Access](https://www.metmuseum.org/about-the-met/policies-and-documents/open-access) (CC0).

## License

[GPL-3.0](LICENSE).
