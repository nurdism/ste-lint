# ste-lint

ste-lint checks Markdown documentation against ASD-STE100 Simplified
Technical English, Issue 9. It reports each word that the dictionary does not
approve, each sentence that is too long, and each grammar rule that a machine
can find.

```sh
npx ste-lint extract                        # one time: download the PDF, make ste-dictionary.tsv
npx ste-lint docs README.md                  # check the files
```

## The dictionary

ASD owns the copyright of the specification and of its dictionary. Thus this
package does not contain the dictionary. You make it one time from the
specification. ASD gives the specification free of charge at
<https://www.asd-ste100.org>.

Without a PDF, `ste-lint extract` downloads it
from that site one time and keeps it in the cache. The next extract uses the
cached PDF. `--refresh` downloads it again.

The cache directory is `~/Library/Caches/ste-lint` on macOS,
`%LOCALAPPDATA%\ste-lint\Cache` on Windows, and `$XDG_CACHE_HOME/ste-lint`
(or `~/.cache/ste-lint`) on Linux. `STE_LINT_CACHE` sets a different directory.

```sh
ste-lint extract                                       # downloads the PDF, writes ste-dictionary.tsv
ste-lint extract ASD-STE100_ISSUE9.pdf                 # writes ste-dictionary.tsv
ste-lint extract ASD-STE100_ISSUE9.pdf -o dict.tsv     # writes dict.tsv
```

The checker finds the dictionary in this sequence:

1. The `--dictionary <FILE>` option
2. The `STE_LINT_DICTIONARY` environment variable
3. The `dictionary` key of the configuration
4. The file `ste-dictionary.tsv` in the current directory

Do not publish the dictionary file. Keep it out of a public repository.

### Without the dictionary

The `--no-dictionary` option, or `"dictionary": false` in the configuration,
starts the checker with no dictionary. Then rules 1.1, 1.5, and 1.6 do not
apply. The other rules apply. Use this option to try the checker before you
get the specification.

```sh
npx ste-lint --no-dictionary docs
```

Without a dictionary, rules 3.4 and 3.6 find fewer verbs. They find only a
past participle that ends in "-ed", and the irregular past participles that
the checker knows.

## Usage

```
ste-lint [OPTIONS] <PATH>...
```

Each path is a Markdown file, or a directory that the checker searches for
Markdown files. Without a path, the checker searches the current directory. It
does not read a directory whose name starts with a dot, `node_modules`, or
`target`.

| Option | Effect |
|--------|--------|
| `--config <FILE>` | The configuration file |
| `--no-config` | Do not read a configuration file |
| `--print-config` | Print the configuration that applies, as JSON |
| `--list-rules` | Print each rule and its default level |
| `--dictionary <FILE>` | The dictionary file |
| `--terms <FILE>` | Your list of technical nouns and technical verbs (repeat for more) |
| `--rule <RULE>=<LEVEL>` | Set a rule to `off`, `warning`, or `error` (repeat for more) |
| `--strict` | An unknown word is an error, not a warning |
| `--voice` | Also report the passive voice with no agent |
| `--no-long-dash` | Report the long dash (U+2014) as an error |
| `--procedural` | Each file is a procedure |
| `--warnings-as-errors` | Give exit code 1 when only warnings occur |
| `--file <FILE>` | A Markdown file to check, the same as a path argument (repeat for more) |
| `--exclude <PATH>` | Do not check this path, or the paths of this glob (repeat for more) |
| `--format <FORMAT>` | `text`, `json`, or `github` |
| `--quiet` | Print only the summary |
| `--no-dictionary` | Check with no dictionary: rules 1.1, 1.5, and 1.6 do not apply |
| `--stats` | Print the size of the dictionary |

The exit code is 0 when the files obey the rules, 1 when an error occurs, and
2 when the checker can not start.

### The configuration

A configuration file keeps the settings of a project. The checker looks for
`.stelintrc`, `.stelintrc.json`, `.stelintrc.js`, `.stelintrc.ts`,
`ste-lint.config.*`, or the `"ste-lint"` key of `package.json`. It looks in
the current directory, then in each parent directory until the directory
that holds `.git`.

```sh
ste-lint init        # writes .stelintrc.json (--js and --ts are also available)
```

```json
{
  "$schema": "https://unpkg.com/ste-lint/schema.json",
  "paths": ["docs", "README.md"],
  "terms": ["firmware"],
  "strict": true,
  "rules": { "LONG-DASH": "error" },
  "words": { "click": "select" },
  "overrides": [{ "files": ["docs/procedures/**"], "procedural": true }]
}
```

The file also sets the limits, the word lists of the rules, and settings for
some files only. [docs/configuration.md](docs/configuration.md) gives each key.

### The technical terms

Rules 1.5 and 1.12 permit the technical nouns and the technical verbs of your
subject field. Write them in a text file, one term on each line. A `#` starts
a comment. The checker also accepts each term with an added "s".

```
# technical-terms.txt
firmware
sketch        # the 2D profile of a part
```

```sh
ste-lint --terms technical-terms.txt --strict docs
```

Add a term only when the text uses it as a noun or as a verb of the subject
field. Also, no approved word must give the same meaning.

### Markers in the Markdown

| Marker | Effect |
|--------|--------|
| `<!-- ste: procedural -->` | The file is a procedure: a sentence has a maximum of 20 words, not 25 |
| `<!-- ste: disable STE-1.5, GR-7 -->` | The rules are off for the full file |
| `<!-- ste: ignore -->` ... `<!-- ste: end-ignore -->` | The checker does not read the lines between the two markers |

Each marker must start its line. The checker does not read code blocks,
inline code, link targets, or raw HTML.

## The rules

| Rule | Subject | Severity |
|------|---------|----------|
| 1.1 | The dictionary has no approval for the word | error |
| 1.5 | The word is not in the dictionary, thus it can be a technical noun | warning, or an error with `--strict` |
| 1.6 | The dictionary gives the word as a technical noun, and not as a verb | warning |
| 1.14 | American English spelling | error |
| 3.4 | An auxiliary verb makes a tense that is not approved | error |
| 3.5 | The "-ing" form makes a progressive tense | error |
| 3.6 | The passive voice, with a known agent after "by" | error |
| 3.6 | The passive voice, with no agent | only with `--voice` |
| 4.2 | A contraction | error |
| 5.1 | A procedural sentence of more than 20 words | error |
| 6.3 | A descriptive sentence of more than 25 words | error |
| 6.6 | A paragraph of more than six sentences | error |
| 8.1 | A semicolon | error |
| GR-6 | A Latin abbreviation | error |
| GR-7 | Language that is not gender neutral | error |
| LONG-DASH | A long dash (U+2014) | only with `--no-long-dash` |
| WORD | A word of the `words` key of the configuration | error |

The configuration can set each rule to `off`, `warning`, or `error`.

**Why the voice report is an option.** A form of "be" with a past participle
has two meanings, and a machine can not select between them. "The data is sent
by the server" is the passive voice. "The switch is closed" is an adjective,
and rule 3.3 permits it. Only the word "by" gives a sure answer.

A machine can not apply the rules that follow. A person must apply them:

- Rules 1.2 and 1.3: use each approved word only as the part of speech and
  with the meaning that the dictionary gives.
- Rule 2.1: write a noun cluster of no more than three words.
- Rule 4.3: put a complex text in a vertical list.
- Rule 9.3: do not make a phrasal verb.
- Rule 9.4: use one term for one item, in each document.

## In CI

Keep the dictionary file outside the repository, for example in a CI secret.
Then give its path in `STE_LINT_DICTIONARY`.

```yaml
- run: echo "$STE_DICTIONARY" > "$RUNNER_TEMP/ste-dictionary.tsv"
  env:
    STE_DICTIONARY: ${{ secrets.STE_DICTIONARY }}
- run: npx ste-lint --strict --terms technical-terms.txt docs
  env:
    STE_LINT_DICTIONARY: ${{ runner.temp }}/ste-dictionary.tsv
```

## For AI agents

[docs/agents.md](docs/agents.md) tells how to connect ste-lint to an AI
coding agent. The package holds a skill in `skills/ste-lint/`: it tells an
agent how to write STE and how to correct each finding.

```sh
cp -r node_modules/ste-lint/skills/ste-lint .claude/skills/
```

## How it operates

The checker is Rust, compiled to one WebAssembly (WASI) file. Node operates it,
thus it operates on each system that has Node 22 or later.

`ste-lint extract` reads the PDF with pdf.js.

## Development

[AGENTS.md](AGENTS.md) gives the layout and the conventions of the source.

```sh
cargo test                 # the Rust tests
npm test                   # the Rust tests, the WebAssembly build, and the CLI tests
npm pack --dry-run         # the files of the package
```

The tests need the dictionary in `.local/dictionary.tsv` (Git ignores it), or
in `STE_LINT_DICTIONARY`:

```sh
node bin/ste-lint.js extract ASD-STE100_ISSUE9.pdf -o .local/dictionary.tsv
```

## License

MIT. ASD-STE100 is a registered trademark of ASD. This project has no
connection to ASD.
