# AGENTS.md

Instructions for an AI agent that changes the ste-lint source. For an agent
that uses ste-lint on a different project, read `docs/agents.md` and the
skill in `skills/ste-lint/`.

## Commands

```sh
cargo test                  # the Rust unit tests and tests/
npm run build               # makes ste-lint.wasm (needs the wasm32-wasip1 target)
npm test                    # cargo test, the build, then node --test test/*.test.js
cargo fmt                   # max_width is 120 (rustfmt.toml)
cargo clippy --all-targets  # must give no warnings
```

`.cargo/config.toml` sets `warnings = "deny"`. A warning stops the build.

The tests need the dictionary in `.local/dictionary.tsv`, or in
`STE_LINT_DICTIONARY`. Make it from the specification PDF:

```sh
node bin/ste-lint.js extract ASD-STE100_ISSUE9.pdf -o .local/dictionary.tsv
```

## Do not do these things

- Do not commit a `.tsv` file or a part of the dictionary. ASD owns its
  copyright. `.gitignore` excludes `*.tsv`. Test data in `src/dict.rs`
  (`Dictionary::for_tests`) holds only a small set of entries.
- Do not add a Rust dependency. The crate has none, and the WebAssembly file
  stays small. `src/json.rs` reads and writes JSON for this reason.
- Do not add an npm dependency for a small task. The package has one:
  `pdfjs-dist`, for `ste-lint extract`.
- Do not use `println!` for the report. Use `Report` in `src/main.rs`. It
  keeps the exit code when stdout closes early (`tests/closed_stdout.rs`).

## The layout

| File | Contents |
|------|----------|
| `src/main.rs` | The command line, the file search, the report formats |
| `src/config.rs` | The configuration: keys, validation, globs, `overrides`, `--print-config` |
| `src/json.rs` | The JSON reader and writer |
| `src/rules.rs` | The rule registry (`RULES`), the word lists, the checker |
| `src/md.rs` | Markdown to prose blocks, and the `<!-- ste: ... -->` markers |
| `src/text.rs` | Sentences and tokens |
| `src/dict.rs` | The dictionary file |
| `bin/ste-lint.js` | The npm command: `extract`, `init`, and the checker |
| `lib/run.js` | Runs `ste-lint.wasm` under WASI, and gives it the configuration |
| `lib/config.js` | Finds and loads the configuration file. The package export |
| `lib/config.d.ts` | The `Config` type |
| `lib/extract.js` | Makes the dictionary from the PDF |
| `schema.json` | The JSON Schema of the configuration |

## How the configuration gets to the checker

The checker is WebAssembly and can not run JavaScript. Thus `lib/run.js`
finds the file (`lib/config.js`), loads it, and gives it to the checker as
JSON in `STE_LINT_CONFIG_JSON`. `STE_LINT_CONFIG_PATH` gives the WASI path of
the file. The checker (`Config::from_json`) validates each key. The native
build reads only `--config <FILE.json>`.

## To add a configuration key

Change each of these files:

1. `src/config.rs`: `TOP_KEYS` (or `LIMIT_KEYS`, `OVERRIDE_KEYS`), the
   `Config` struct, `from_json`, and `to_json`
2. `src/main.rs`: the command-line option and `apply_options`, if the key has one
3. `schema.json`
4. `lib/config.d.ts`
5. `docs/configuration.md`
6. A test in `src/config.rs`, and in `test/config.test.js` if Node is part of it

## To add a rule

1. `src/rules.rs`: add a `RuleInfo` to `RULES`, then the check. Give each
   `Finding` the identifier of the rule
2. `schema.json` (`definitions.rules.properties`) and `lib/config.d.ts` (`RuleId`)
3. The rule tables in `README.md` and `docs/configuration.md`
4. The fix in `skills/ste-lint/rules.md`
5. A test in `src/rules.rs`

A rule that a person must apply gives too many wrong reports. Do not add a
rule that needs a part-of-speech analysis of the full sentence.

## The style of the text

Write the comments, the messages, and the documentation in ASD-STE100
Simplified Technical English, as the current text does. Write short
sentences in the active voice. Do not use contractions, semicolons, or Latin
abbreviations. To check a document for the grammar rules only:

```sh
node bin/ste-lint.js --dictionary .local/dictionary.tsv \
  --rule 1.1=off --rule 1.5=off --rule 1.6=off docs
```

## To release

1. Set the same version in `package.json` and `Cargo.toml`. Run `npm install`
   to update `package-lock.json`
2. Commit, then push a tag: `git tag v0.2.0 && git push origin v0.2.0`

The tag starts `.github/workflows/release.yml`. It runs CI, publishes to npm
with trusted publishing (OIDC, no token), and makes a GitHub release. CI gets
the dictionary from the `STE_DICTIONARY` secret: the gzip of the file, in
base64.
