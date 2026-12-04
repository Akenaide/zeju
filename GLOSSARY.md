# Zeju

Zeju lets you fuzzy-pick a `just` recipe and runs it in a new pane of whatever terminal environment you are in.

## Language

**Provider**:
The terminal app or multiplexer zeju runs inside and asks to open a new pane: zellij, Rex, tuios or herdr.
_Avoid_: multiplexer, backend, host

**Current window**:
The terminal zeju itself runs in, used to run the recipe when no Provider is found.
_Avoid_: terminal fallback, plain terminal
