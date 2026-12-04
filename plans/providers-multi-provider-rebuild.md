# Zeju: multi-provider rebuild

## Context
Zeju was written for Zellij only: `main.rs` hard-requires `zellij` and always spawns the picked recipe with `zellij run`. Kevin now works in Rex, tuios and herdr too. Zeju must detect its **Provider** and open the recipe in a new pane through it; with no Provider it runs the recipe in the **current window**. Justfile discovery / `just --list` parsing / fzf selection stay as is.

## Glossary (write to `GLOSSARY.md` once out of plan mode)
- **Provider**: the terminal app or multiplexer zeju runs in, and asks to open a new pane (zellij, Rex, tuios, herdr).
- **Current window**: where zeju runs the recipe when no Provider is found.

## Provider facts
| Provider | Detected by | Run recipe in a new pane |
|---|---|---|
| tuios  | `TUIOS_ENV=1` | `tuios split-window -s $TUIOS_SESSION right -- just --justfile F R` |
| herdr  | `HERDR_PANE_ID` | `herdr pane split --current --direction right --focus --cwd $PWD` → JSON, id at `.result.pane.pane_id` → `herdr pane run <id> just --justfile F R` |
| zellij | `ZELLIJ` | `zellij run --name "just: R" -- just --justfile F R` (today's behaviour) |
| rex    | `REX_BLOCK` | `rex split -b $REX_BLOCK --split=right -- just --justfile F R` |

Detection order: tuios, herdr, zellij, rex. Rex is the terminal app, so a multiplexer inside it sets both env vars and the inner one must win (one-line code comment, no ADR). Accepted limits: unsupported multiplexer inside Rex (tmux) → Rex split; leaked env var → wrong Provider. No `ZEJU_PROVIDER` override.

Decided: new pane takes focus (each tool's default; herdr needs explicit `--focus`). Only zellij names the pane. Recipe arguments stay out of scope.

## Design
New `src/provider.rs`:
- `enum Provider { Tuios, Herdr, Zellij, Rex, Terminal }` — `Terminal` = current window.
- `fn detect(env: impl Fn(&str) -> Option<String>) -> Provider` — env injected so tests don't touch the process env.
- `fn binary(&self) -> &str` — for the dependency check (`Terminal` → `just`).
- `fn run_command(&self, env, justfile: &Path, recipe: &str) -> Command` — tests inspect `get_program()` / `get_args()`, no spawning.
- `fn fallback_message(env) -> Option<&'static str>` — "zeju: no provider found, running in the current window." unless `ZEJU_QUIET=1`.
- Herdr: `fn parse_pane_id(split_stdout: &str) -> Option<String>` with `serde_json` (new dependency).

`main.rs`: deps check becomes `["just", "fzf", provider.binary()]`; the `zellij run` block becomes provider dispatch; on `Terminal` print `fallback_message` to stderr if Some.

## TDD steps (tests in `src/provider.rs`, GWT comment above each like the existing tests)
1. **Red** `test_detect_returns_zellij_when_zellij_env_set` — Given {ZELLIJ=0}, Then Zellij. Fails on assertion (stub returns Terminal). **Green** enum + `ZELLIJ` arm.
2. **Red** `test_detect_returns_rex_when_rex_block_set` — Given {REX_BLOCK=block:x}, Then Rex. **Green** arm.
3. **Red** `test_detect_returns_tuios_when_tuios_env_is_1` — Given {TUIOS_ENV=1}, Then Tuios. **Green** arm.
4. **Red** `test_detect_returns_herdr_when_herdr_pane_id_set` — Given {HERDR_PANE_ID=w1:p1}, Then Herdr. **Green** arm.
5. **Red** `test_detect_prefers_multiplexer_over_rex` — Given {REX_BLOCK, ZELLIJ}, Then Zellij. **Green** order. **Refactor** ordered table `[(var, Provider)]`.
6. **Red** `test_detect_falls_back_to_terminal_outside_any_provider` — Given {}, Then Terminal. (Likely green at once from the stub; if so, say so and keep it as a guard.)
7. **Red** `test_terminal_run_command_runs_just_in_place` — Then `just --justfile /p/justfile build`. **Green** Terminal arm.
8. **Red** `test_fallback_message_shown_by_default` — Given {}, Then Some("zeju: no provider found, running in the current window."). **Green**.
9. **Red** `test_fallback_message_hidden_when_zeju_quiet` — Given {ZEJU_QUIET=1}, Then None. **Green**.
10. **Red** `test_zellij_run_command_names_pane_after_recipe` — Then `zellij run --name "just: build" -- just --justfile /p/justfile build`. **Green** move builder from `main.rs:115-125`.
11. **Red** `test_rex_run_command_splits_current_block` — Given REX_BLOCK=block:x, Then `rex split -b block:x --split=right -- just --justfile /p/justfile build`. **Green**.
12. **Red** `test_tuios_run_command_targets_current_session` — Given TUIOS_SESSION=s1, Then `tuios split-window -s s1 right -- just ...`. **Green**.
13. **Red** `test_herdr_parse_pane_id_reads_split_output` — Given a real `herdr pane split` stdout captured first, Then Some("w1:p3"-style id). **Green** `serde_json` lookup of `/result/pane/pane_id`.
14. **Red** `test_herdr_run_command_runs_in_given_pane` — Given pane id w1:p3, Then `herdr pane run w1:p3 …`. Before writing it, check on a real herdr whether `pane run` takes argv or one shell string; if a string, the test uses a recipe path with a space and asserts it is quoted. **Green**.
15. Wire `main.rs` (deps, dispatch, herdr split → parse → run, fallback message). Process glue, verified manually. **Refactor** delete zellij-only code; README: requirements, zellij keybinding kept, "run `zeju` in any pane" for the others, `ZEJU_QUIET`.

## Verification
- `cargo test` — whole suite green (existing 5 + new).
- Manual in zellij / rex / tuios / herdr: `zeju` in this repo, pick `default`, a focused new pane runs `just --list`.
- `env -u REX_BLOCK zeju` prints the fallback message then runs in place; with `ZEJU_QUIET=1` it is silent.

## Checklist
- [x] Every production change has a failing test (except main wiring, verified manually)
- [x] Scope stops at the tests: no config file, no provider override, no recipe arguments
- [x] Comments only where the WHY is non-obvious (detection order)
