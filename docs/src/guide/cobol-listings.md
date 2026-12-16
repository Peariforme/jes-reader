# COBOL compiler listings

When a job compiles a COBOL program (the `COBOL` step of `IGYWCL`, `IGYWCLG` or your own procedure running `IGYCRCTL`), open its `SYSPRINT`: JES Reader reads the Enterprise COBOL listing and reports the compiler messages like any other failure.

## What is reported

Each `IGY` message is reported with the severity printed in the listing, which is the one that set the return code of the step:

| Letter | Severity | Return code | Reported as |
| --- | --- | --- | --- |
| `I` | informational | 0 | not reported |
| `W` | warning | 4 | warning |
| `E` | error | 8 | error |
| `S` | severe | 12 | error |
| `U` | unrecoverable | 16 | error |

The message starts with the source line it is about: `Line 71: Data name not defined: "FIRST-INN" was not defined as a data-name.` When the compilation ends with a severity of 8 or more, one more error sits on the `End of compilation` line, with the messages that caused it.

Messages 8000 to 8999 (`FLAGSTD` option) report deviations from the COBOL standard, not errors, and are not reported. An installation can change the severity of a message with the `MSGEXIT` exit: the letter in the listing still decides.

## Embedded messages and the summary

The compiler prints its messages twice when the `FLAG` option has a second level (`FLAG(I,I)`, `FLAG(W,W)`): under the source line, after `==000071==>`, and in the summary at the end of the listing. JES Reader reports each message once, on the source line. Without embedded messages, it reports the summary entries, each linked to its source lines.

A listing with several programs (batch compilation) is read program by program: each has its own line numbers and its own entry in the Outline.

## Navigation

- **Ctrl+click** on the line number of a message (`==000071==>`, `     71  IGYPS2121-S`), on its ID, or on a number of `Same message on line:` goes to that line of the source listing.
- **Hover** on a message ID: what it usually means and what to check, the source lines, what its severity means for the compilation, and the compiler phase that issued it. IBM does not explain the messages of the data and procedure scans (`IGYDS`, `IGYPS`, `IGYPA`…) one by one: their meaning is in the message text and the Language Reference.
- **Outline**: one entry per program, with its return code and its messages.

The catalog explains the messages met most often: undefined or ambiguous names, missing copybooks, invalid words, incomplete conditions, unreachable code, a compiler short of storage… [Ask for another one](https://github.com/Peariforme/jes-reader/issues/new?template=message.yml) with its ID and one anonymized line.
