# Keyboard

The defaults, from `crates/tern/src/keymap.rs`. Every global shortcut can be rebound in Settings → Shortcuts.

## Global shortcuts

| Action | macOS | Windows / Linux |
| --- | --- | --- |
| Host picker | ⌘K | Ctrl+Shift+K |
| Search hosts (sidebar) | ⇧⌘F | Ctrl+Alt+F |
| New connection | ⌘N | Ctrl+Shift+N |
| Snippets | ⇧⌘S | Ctrl+Alt+S |
| Browse files (SFTP) | ⇧⌘O | Ctrl+Alt+O |
| Settings | ⌘, | Ctrl+, |
| Toggle sidebar | ⌘B | Ctrl+Shift+B |
| Split right / down | ⌘D / ⌘⇧D | Ctrl+Shift+D / Ctrl+Alt+D |
| Move between panes | ⌥⌘ + arrows | Ctrl+Alt + arrows |
| Find in scrollback | ⌘F | Ctrl+Shift+F |
| Fill password (`sudo` / `sudo-rs`) | ⌘\\ | Ctrl+Shift+\\ |
| Close pane / tab | ⌘W | Ctrl+Shift+W |
| Next / previous tab | ⇧⌘] / ⇧⌘[ | Ctrl+Shift+] / Ctrl+Shift+[ |
| Switch to tab 1–9 | ⌘1 … ⌘9 | Alt+1 … Alt+9 |
| Back / forward | ⌘[ / ⌘] | Alt+← / Alt+→ |
| Text size | ⌘= / ⌘− / ⌘0 | Ctrl+= / Ctrl+− / Ctrl+0 |

On Windows and Linux, Fill password is `Ctrl+Shift+\` rather than `Ctrl+\`, because `Ctrl+\` alone sends `SIGQUIT` in a terminal.

## Connections Directory

When viewing Connections with no input focused:

| Key | Action |
| --- | --- |
| `↑` / `↓` or `k` / `j` | Move selection and update the Host Inspector |
| `↵` | Connect to the selected host |
| `⌘↵` (`Ctrl+↵`) | Open the selected host in a new tab |
| `/` | Focus the directory filter box (`Esc` returns focus to the list) |
| `i` | Toggle the Host Inspector |
| `e` | Edit the selected host |
| `c` | Copy the selected host's `ssh` command |
| `Esc` | Clear filter, close Inspector, or reset scope/group |

## Context menus & faceted search

- **Context menus:** capture keyboard focus while open — use `↑`/`↓` to navigate, `↵` to run, and `Esc` to close without sending keys to the terminal.
- **Faceted filter tokens:** type `@active` (or `@live`), `#tag`, or `g:group` in the `⌘K` host picker, Connections Directory filter, or sidebar search box to narrow large fleets instantly.
