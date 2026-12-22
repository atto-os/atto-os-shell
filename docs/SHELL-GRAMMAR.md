# Shell grammar (attos-shell)

The shell foundation is two small pieces: a fail-closed tokenizer and a
bounded command registry. Both model checks only — they are not
implementation proofs for the full runtime shell.

## Tokenizer grammar

```
line    := WS* (token WS*)* WS*
token   := word | quoted
word    := (word-char | escape | quoted)*
escape  := '\' <any>          // literal next char; keeps the token alive
quoted  := single | double
single  := '\'' literal* '\'' // fully literal, no escapes inside
double  := '"' inner  '"'     // backslash escapes honored inside
```

Fail-closed rules:

- An unclosed single or double quote is `UnclosedQuote`.
- A backslash at end of input is `TrailingEscape`.
- Whitespace outside quotes separates tokens; whitespace inside quotes
  is content.
- An explicitly quoted empty string (`''` or `""`) is preserved as one
  empty argument, so argument positions survive round-trips.

## Registry

- Fixed capacity `MAX_COMMANDS = 8`; registration is reject-not-overwrite.
- `register` fails with `Duplicate` (name already present) or
  `RegistryFull` (no free slot).
- `dispatch` tokenizes the line, looks up the head token, and returns
  the command's result string, or `Unknown` when there is no head
  token or no matching command.

## Conventions shared with the fleet

- Deterministic ordering: dispatch order follows line order; there is no
  hidden scheduling.
- Reject-not-wrap everywhere: overflow is an error, never a silent
  eviction.
