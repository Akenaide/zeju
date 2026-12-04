# Zeju 🥢

A fast, interactive command launcher combining [Just](https://github.com/casey/just) and [fzf](https://github.com/junegunn/fzf) with your terminal's panes.

**Zeju** lets you fuzzy-find a `just` recipe (complete with docstrings) and runs it in a new pane of its **provider**: the terminal app or multiplexer it runs in.

| Provider | Detected by | Where the recipe runs |
|---|---|---|
| tuios | `TUIOS_ENV=1` | new window split to the right |
| herdr | `HERDR_PANE_ID` | new pane split to the right |
| [Zellij](https://zellij.dev/) | `ZELLIJ` | new tiled pane named `just: <recipe>` |
| Rex | `REX_BLOCK` | new block split to the right |

Providers are checked in that order, so a multiplexer running inside Rex wins.
With no provider, zeju runs the recipe in the current window and says so on stderr; set `ZEJU_QUIET=1` to silence that message.

## Requirements

Ensure you have the following installed and in your `$PATH`:
- `just`
- `fzf`
- the CLI of your provider (`tuios`, `herdr`, `zellij` or `rex`), if any

## Installation

Since this tool is built in Rust, you can compile and install it directly via Cargo:

```bash
cargo install --path .
```

Make sure that `~/.cargo/bin` is in your `$PATH`.

## Usage

Run `zeju` in any pane of your provider (or in a plain terminal).

### Zellij keybinding

The best way to use `zeju` is by binding it to a keyboard shortcut in Zellij so it opens in a temporary floating pane.

Add the following to your Zellij `config.kdl` file to bind it to `Ctrl+g` -> `p` -> `j` (or any binding of your choice). For example, under the `shared_except` or a custom mode:

```kdl
keybinds {
    normal {
        // Example binding: Ctrl + g, then p, then j
        bind "Ctrl g" { SwitchToMode "Locked"; }
    }
    locked {
        bind "p" { SwitchToMode "Pane"; }
        bind "j" { Run "zeju" { floating true; close_on_exit true; }; SwitchToMode "Normal"; }
    }
}
```

*Note: The exact configuration depends on your existing keybinding modes. The key part is using the `Run "zeju" { floating true; close_on_exit true; }` action.*

When you trigger the binding:
1. A floating pane will open with an interactive `fzf` menu of your project's `just` recipes.
2. Select the recipe you want.
3. The floating pane closes, and a new tiled pane opens running your selected `just` command.

## TODOs
- Support prompting for `just` job arguments directly from the UI.
- Investigate using `just --choose --chooser fzf` combined with `--shell zellij --shell-arg run --shell-arg -- --shell-arg just` to fully offload parsing and interactive selection to `just` while maintaining Zellij pane integration.
