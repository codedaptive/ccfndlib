# ccfndlib

Compact repository findings for Code Chi. Development bootstrap. No stable version has been released.

The Rust `ccfndlib` library and `ccfnd` CLI file and retrieve observations and tally observations separately from accepted obligations. The caller supplies a repository-local SQLite file path shared across its worktrees; the library does not discover a checkout. Lifecycle operations, dispatch and work-order creation are not part of this slice.

## CLI

Run `ccfnd --db PATH file`, `get` or `tally`, supplying one JSON object on standard input. A successful call writes one JSON object and a newline to standard output. For example:

```sh
printf '%s\n' '{"source":"change:C7","revision":"a61fe92","path":"src/lib.rs","line":28,"by":"reviewer","category":"test","severity":2,"evidence":"Missing empty case","dedupe_key":"case-1","links":["wo:W8"],"obligation":{"id":"O3","accepted_by":"owner"}}' | ccfnd --db /path/to/findings.sqlite file
printf '%s\n' '{"id":"1"}' | ccfnd --db /path/to/findings.sqlite get
printf '%s\n' '{}' | ccfnd --db /path/to/findings.sqlite tally
```

Use the ID returned by `file` in a subsequent `get`; `1` is only an example. `file` returns `id` and `created`; `get` returns the input fields, ID and `status: "open"`; `tally` returns `observations` and `obligations`. On error, the CLI exits nonzero and writes a JSON object such as `{"error":"invalid"}` to standard error. Error kinds are `invalid`, `not_found`, `conflict` and `storage`.

`source`, `revision`, repository-relative `path`, `by`, `category` and `evidence` are nonblank strings; `severity` is an integer from 1 to 3. `line` is optional and positive, `dedupe_key` is an optional nonblank string, `links` is an ordered array of nonblank strings that defaults to empty, and `obligation` is optional but, when present, requires nonblank `id` and `accepted_by`. Omitted optional values read back as null. Supplied text is preserved.

Without a deduplication key, each filing creates a new observation. With a key, a repeat in the same source returns the original ID without changing the first record. A repeat with a different obligation is a conflict. The obligation tally counts distinct accepted obligation IDs, not links or filing calls.

## Rust interface

Open a store with `ccfndlib::Store::open(path)`, then use `file(FileInput)`, `get(&str)` and `tally()`. Each returns a `Result`; `Error::kind()` provides the same error names as the CLI. A valid new database path needs an existing parent directory.

## Configuration

`ccfndlib::findings_config(directory)` returns a `ccutillib` `ConfigFile` for `<directory>/.code-chi/findings.toml`. The caller supplies the directory and its own typed, serde-serializable settings; ccutillib handles the file. Use `write(&settings)` and `read::<Settings>()` for typed write and read-back. Reading a missing configuration returns `None` without creating it or relocating an old file. To move a caller-selected old file, explicitly call `relocate_from(&old_path)` and then read the settings at the destination.

Configuration does not select the SQLite database path or add a setup CLI: callers continue to supply the store path explicitly.
