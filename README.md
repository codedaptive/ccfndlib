<img src="docs/assets/ccfndlib-hero.png" alt="Code Chi ccfndlib. Track findings and decisions." width="100%">

<div align="center">

# Code Chi findings library (ccfndlib)

**Keep the evidence from every review. Count each accepted obligation once.**

[![Rust edition](https://img.shields.io/badge/Rust-2021-934b32)](crates/ccfndlib/Cargo.toml)
![Release status](https://img.shields.io/badge/status-in_development-305f73)

[Try the CLI](#try-the-cli) · [Finding fields](#finding-fields) · [Rust API](#rust-api) · [Configuration](#configuration) · [Tests](#tests)

</div>

A reviewer spots a missing check for empty input. A test run catches the same bug. The maintainer accepts one fix. The repository now has **two observations and one accepted obligation**.

`ccfndlib` stores both reports in SQLite, including who filed each one, the revision they saw and the evidence they collected. Rust applications can use the library directly. Scripts can use [`ccfnd`](crates/ccfnd), the JSON command-line client.

The project is in development with no stable release yet. You can [record decisions](#record-a-decision) and [look up review guidance](#configuration). The caller authenticates the actor, enforces policy and decides whether to create or dispatch work.

Licensed under the [MIT License](LICENSE.md). Copyright (c) 2026 Codedaptive.

## Try the CLI

From the repository root, use a Rust toolchain with Cargo and a POSIX shell. The build uses bundled SQLite and the crates.io [`ccutillib` dependency](crates/ccfndlib/Cargo.toml); the workspace lockfile resolves it to version 1.0.0. This example creates a fresh temporary database.

```sh
cargo build --locked -p ccfnd
db="$(mktemp -d)/findings.sqlite"
fnd() { target/debug/ccfnd --db "$db" "$1"; }

review='{
  "source": "review:C7", "revision": "a61fe92", "path": "src/parser.rs",
  "line": 28, "by": "reviewer", "category": "validation", "severity": 2,
  "evidence": "The parser reads the first byte before checking the length.",
  "dedupe_key": "empty-input",
  "obligation": {"id": "O3", "accepted_by": "maintainer"}
}'

# File the review, then retry the same request.
printf '%s\n' "$review" | fnd file
printf '%s\n' "$review" | fnd file

# Attach independent test evidence to the same obligation.
fnd file <<'JSON'
{
  "source": "ci:42", "revision": "a61fe92", "path": "src/parser.rs",
  "line": 28, "by": "ci", "category": "test", "severity": 2,
  "evidence": "The empty_input test panics at line 28.",
  "obligation": {"id": "O3", "accepted_by": "maintainer"}
}
JSON

printf '%s\n' '{}' | fnd tally
```

The retry returns the first ID with `created: false`. The test report gets its own ID. Both records point to `O3`.

```jsonl
{"id":"1","created":true}
{"id":"1","created":false}
{"id":"2","created":true}
{"observations":2,"obligations":1}
```

Retrieve the review with the exact string ID returned by `file`. In this fresh database, the first ID is `"1"`.

```sh
printf '%s\n' '{"id":"1"}' | fnd get
```

`get` returns the original fields together with `id` and `status: "open"`. Each command reads one JSON object from standard input and writes one newline-terminated JSON object to standard output. On failure, the CLI exits nonzero and writes an object such as `{"error":"invalid"}` to standard error.

## Finding fields

The [`file` request](crates/ccfndlib/src/file_input.rs) preserves supplied text and rejects unknown fields.

| Field | Required | Value |
| --- | --- | --- |
| `source`, `revision` | Yes | Nonblank strings identifying the report source and the revision examined |
| `path` | Yes | Nonblank repository-relative path that stays inside the repository |
| `by`, `category`, `evidence` | Yes | Nonblank strings naming the reporter, classifying the finding and describing the evidence |
| `severity` | Yes | Integer from 1 to 3 |
| `line` | No | Positive integer |
| `dedupe_key` | No | Nonblank string scoped to the source |
| `owner`, `group_id` | No | Nonblank strings for responsibility and grouping; neither accepts work |
| `links` | No | Ordered array of nonblank strings, defaulting to `[]` |
| `obligation` | No | Object with nonblank strings `id` and `accepted_by` |

Omitted `line`, `dedupe_key` and `obligation` fields read back as `null`.

### Retries and counting

- Without a `dedupe_key`, every valid filing creates a new observation.
- Reusing a `source` and `dedupe_key` returns the original ID and leaves the first record intact, even if the evidence changes.
- Adding, removing or changing the obligation on a retry, including changing `accepted_by`, returns `conflict`.
- `tally` counts all stored observations and distinct accepted obligation IDs. An observation without an obligation contributes only to the observation count. Links have no effect on either count.

## Record a decision

The review above already has an accepted obligation. Record the fix against that finding, then inspect its history:

```sh
fnd decide <<'JSON'
{"id":"1","actor":"maintainer","action":"resolve","fix_id":"change:C8","reason":"The parser now checks for empty input.","decision_id":"D7"}
JSON
printf '%s\n' '{"id":"1"}' | fnd get
```

`decide` returns the resulting finding. Each decision requires `id`, `actor`, `action` and a nonblank `reason`. You can include `evidence` and a `decision_id`. The store appends the decision and its UTC time to `history` atomically.

| Action | Additional fields and effect |
| --- | --- |
| `assign`, `group`, `link` | Set `owner`, set `group_id` or attach an existing `work_id`, respectively. Status and acceptance stay unchanged. |
| `dismiss`, `defer` | Record why the finding was dismissed or what it awaits. Deferral requires an owner. |
| `consolidate` | Point `into_id` at another open finding. Both observations retain their evidence. |
| `authorize` | Supply `obligation_id` and `scope`. The actor becomes `accepted_by`. |
| `resolve` | Supply `fix_id` for an authorized finding or an open one with explicit acceptance. |
| `reopen` | Create a fresh open observation linked to a dismissed, deferred, consolidated or resolved finding. The original disposition stays intact. The successor inherits no acceptance, work links or deduplication key. |

Retrying the same decision returns the current record for the same result ID, including the same successor for `reopen`. It adds no event. Without a token, the store compares the typed request, not JSON member order. Reusing a decision ID on the same finding with different content fails. Filing retries compare acceptance at **filing time**, even after authorization.

A forbidden transition exits **2** with `{"error":"conflict"}` on stderr (`Error::IllegalTransition` in Rust). All other failures, including a mismatched retry, exit **1**. Neither writes a result to stdout.

## Rust API

Choose a dedicated SQLite file in an existing directory. Pass the same path to every worktree that should share findings. The caller chooses the path explicitly, so the library needs no checkout discovery.

| [Store](crates/ccfndlib/src/lib.rs) operation | Successful result |
| --- | --- |
| [`Store::open(path)`](crates/ccfndlib/src/open.rs) | A store backed by a new or existing findings database |
| [`store.file(input)`](crates/ccfndlib/src/file.rs) | A `Filed` value with the string `id` and a `created` flag for the supplied `FileInput` |
| [`store.get(&id)`](crates/ccfndlib/src/get.rs) | A `Finding` with the current fields, ID, status and any decision history |
| [`store.decide(decision)`](crates/ccfndlib/src/decide.rs) | The resulting `Finding` for a [`Decision`](crates/ccfndlib/src/decision.rs) |
| [`store.tally()`](crates/ccfndlib/src/count.rs) | A `Tally` with `observations` and `obligations` |

Each operation returns a `Result`. [`Error::kind()`](crates/ccfndlib/src/error_kind.rs) uses the same four names as the CLI.

| Error | What to check |
| --- | --- |
| `invalid` | Command arguments, JSON shape and field values |
| `not_found` | The exact finding ID and database used for the lookup |
| `conflict` | Original acceptance, decision replay arguments or the permitted transition |
| `storage` | Parent directory, file access and database schema |

## Configuration

[`ccfndlib::findings_config(directory)`](crates/ccfndlib/src/findings_config.rs) returns a `ccutillib` `ConfigFile` for `<directory>/.code-chi/findings.toml`. Define your settings with Serde, then use `write(&settings)` and `read::<Settings>()`.

Reading a missing file returns `None` and leaves the filesystem untouched. To move an older file, call `relocate_from(&old_path)` explicitly before reading. Configuration is separate from the database path, which you still supply to `Store::open` or `--db`.

For advisory human review, the repository can set a top-level list in `.code-chi/findings.toml`. For example, `human_review_severities = [1, 3]` selects exactly those two levels. Query severity 2 without opening a database:

```sh
printf '%s\n' '{"directory":".","severity":2}' | target/debug/ccfnd guidance
```

With that example the result is `{"human_review":false}`. A missing file or key gives `null`, while `[]` explicitly selects no levels. Malformed settings or levels outside 1–3 are errors. [`ccfndlib::review_guidance(directory, severity)`](crates/ccfndlib/src/review_guidance.rs) returns `Result<Option<bool>, Error>`. Neither interface creates configuration or enforces a decision.

## Tests

Run the [library](crates/ccfndlib/tests) and [CLI](crates/ccfnd/tests) tests from the workspace root.

```sh
cargo test --locked --workspace
```

The optional [bootstrap validation](crates/ccfnd/tests/bootstrap_validation.rs) files 1,000 observations, retries them and checks that all records and both counts stay unchanged.

```sh
cargo test --locked -p ccfnd --test bootstrap_validation -- --ignored --nocapture
```
