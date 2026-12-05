# oxide spec-kit preset

Project-local preset that overrides three core commands:

- `speckit.clarify`: no 5-question cap; asks with `AskUserQuestion`.
- `speckit.checklist`: no 3+2 question cap; asks with `AskUserQuestion`.
- `speckit.specify`: no cap on `[NEEDS CLARIFICATION]` markers; asks with
  `AskUserQuestion`; first shows the feature description rewritten in
  correct English and uses that as the spec's input.

The command files are copies of the spec-kit 1.2.1.dev0 core commands with
only those changes. After upgrading spec-kit, diff them against the new
core commands and port upstream changes.

Reinstall after editing (`add --dev` copies, it does not link):

```sh
specify preset remove oxide
specify preset add --dev .specify/presets-src/oxide
```
