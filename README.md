# Zeju 🥢

A fast, interactive command launcher combining the power of [Zellij](https://zellij.dev/), [Just](https://github.com/casey/just), and [fzf](https://github.com/junegunn/fzf). 

**Zeju** helps you quickly view and run `just` recipes from within your Zellij session. It pops up an interactive `fzf` menu in a floating pane, lets you fuzzy-find your desired `just` recipe (complete with docstrings), and instantly runs it in a brand new Zellij tiled pane.

## Requirements

Ensure you have the following installed and in your `$PATH`:
- `zellij`
- `just`
- `fzf`

## Installation

Since this tool is built in Rust, you can compile and install it directly via Cargo:

```bash
cargo install --path .
```

Make sure that `~/.cargo/bin` is in your `$PATH`.

## Usage

Simply run `zeju` in your terminal inside a Zellij session.

### Zellij Integration (Recommended)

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
