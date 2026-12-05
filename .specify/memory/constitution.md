<!--
Sync Impact Report
- Version change: 1.1.0 → 1.2.0 (MINOR: new principles and sections)
- Modified principles: none (I-IV unchanged)
- Added principles:
  - V. One Minecraft Version at a Time
  - VI. Accelerated Paths with Exact CPU Fallback
  - VII. Measured Optimization
- Added sections: Project Scope and Technology, Development Workflow
- Moved: "Spec Kit Customization" became part of Development Workflow
  (content unchanged)
- Removed sections: none
- Templates/commands: no changes needed; plan-template's Constitution
  Check reads these principles at runtime
- Follow-up TODOs: none
-->

# oxide Constitution

oxide is a Minecraft server implementation written in Rust, built for
performance. It starts at Minecraft 1.0 and moves up release by release
until it reaches Minecraft 26.3.

## Core Principles

### I. Markdown Line Length

Every Markdown file in the repository (specs, plans, tasks, checklists,
README, docs) MUST keep lines at or below 80 characters. Prose MUST be
wrapped at 80 columns. The only exceptions are lines that cannot be broken
without changing meaning: URLs, table rows and code blocks.

Rationale: files stay readable in terminals and side-by-side diffs, and
reviews show changes per sentence instead of per paragraph.

### II. Questions Through AskUserQuestion

Whenever a command or workflow needs input from the user, it MUST ask with
the `AskUserQuestion` tool, not by printing a question (or a table of
options) and waiting for a typed reply. The recommended option MUST come
first, with "(Recommended)" in its label. Commands MUST NOT add a
"Custom"/"Other" option, because the tool provides one.

Rationale: the user answers by selecting instead of typing option letters,
and answers cannot be misparsed.

### III. No Fixed Question Caps

Commands MUST NOT impose a fixed maximum number of clarification questions.
They ask as many questions as there are material ambiguities and stop when
the ambiguities are resolved or the user says to stop. The existing filters
still apply: only questions whose answers materially change the outcome
are asked, and reasonable defaults are used where they exist.

Rationale: an arbitrary cap forces guesses on decisions that matter, and
guesses cost rework later.

### IV. English Feature Input

When a specification is created, the user's feature description MUST first
be rewritten in grammatically correct English (translated if typed in
another language) and shown to the user. The rewrite MUST preserve the
meaning exactly and keep names, identifiers and code verbatim. The English
text is the one recorded in the spec and used from then on.

Rationale: specs are written in English, and the user sees exactly what
was understood before the spec is built on it.

### V. One Minecraft Version at a Time

The server MUST speak exactly one Minecraft protocol version at a time.
Versions are targeted in ascending release order, starting at 1.0 and
ending at 26.3. Moving to a new version replaces the previous protocol
instead of supporting both. A version step is complete only when a vanilla
client of the new version can do everything the previous step supported.
The last commit of each completed version SHOULD be tagged (e.g. `mc-1.0`).

Rationale: one protocol keeps the code simple; older versions remain
reachable through git history and tags.

### VI. Accelerated Paths with Exact CPU Fallback

Hot workloads, chunk generation first, SHOULD be accelerated with SIMD or
the GPU. GPU support MUST be optional: every GPU path MUST have a CPU path
(SIMD or scalar) that is chosen at runtime when no usable GPU exists, and
both MUST produce identical output for the same input (same seed, same
chunk). The server MUST run correctly on a machine without a GPU.

Rationale: acceleration is the point of oxide, but it must never change
the world or make the server unusable on ordinary hardware.

### VII. Measured Optimization

A change justified as an optimization MUST include a benchmark (e.g.
criterion) that shows the gain against the previous or naive version.
Every optimized path (SIMD, GPU, unsafe or otherwise non-obvious code)
MUST be tested against a straightforward reference implementation for
identical results.

Rationale: unmeasured optimizations add complexity without proof, and
reference tests keep fast paths from drifting from correct behavior.

## Project Scope and Technology

- Language: Rust, with the toolchain version pinned in `mise.toml`.
- Compatibility target: unmodified vanilla clients of the version currently
  targeted (Principle V); no client mods may be required.
- Roadmap: Minecraft 1.0 first, then later releases in order up to 26.3.

## Development Workflow

- Commit messages follow Conventional Commits (`feat:`, `fix:`, `docs:`,
  `refactor:`, `perf:`, `test:`, `chore:`, ...).
- Changes to Spec Kit commands or templates MUST be made through the
  project preset in `.specify/presets-src/oxide`, never by editing
  `.claude/skills/` or `.specify/templates/` directly, since upgrades
  regenerate those. After editing the preset, reinstall it with
  `specify preset remove oxide` followed by
  `specify preset add --dev .specify/presets-src/oxide`.

## Governance

This constitution takes precedence over the default instructions of Spec
Kit commands. When a command's text conflicts with a principle, the
principle wins and the command is fixed through the preset.

Amendments are made with `/speckit-constitution` and follow semantic
versioning: MAJOR for removing or redefining a principle, MINOR for adding
a principle or section, PATCH for wording fixes. `/speckit-analyze` checks
specs, plans and tasks against these principles.

**Version**: 1.2.0 | **Ratified**: 2026-12-04 | **Last Amended**: 2026-12-04
