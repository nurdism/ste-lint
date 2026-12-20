# Configuration

ste-lint reads one configuration file. Each setting of the command line has a
key in the file. The file also sets the level of each rule, the limits, the
word lists, and settings for some files only.

```sh
ste-lint init            # writes .stelintrc.json
ste-lint init --js       # writes ste-lint.config.mjs
ste-lint init --ts       # writes ste-lint.config.ts
ste-lint --print-config  # shows the configuration that applies
```

## The file

The checker looks in the current directory for these names, in this sequence.
Then it looks in each parent directory. It stops after the directory that
holds `.git`.

| Name | Format |
|------|--------|
| `package.json` | The `"ste-lint"` key. The checker uses the file only when it has the key |
| `.stelintrc` | JSON |
| `.stelintrc.json` | JSON |
| `.stelintrc.jsonc` | JSON with comments and trailing commas |
| `.stelintrc.js`, `.mjs`, `.cjs` | JavaScript |
| `.stelintrc.ts`, `.mts`, `.cts` | TypeScript (Node 22.18 or later) |
| `ste-lint.config.json`, `.jsonc`, `.js`, `.mjs`, `.cjs`, `.ts`, `.mts`, `.cts` | The same formats |

Each JSON configuration file accepts comments and trailing commas, but
`package.json` does not.

A JavaScript or TypeScript file exports the configuration as its default
export. The export can also be a function, or an async function, that gives
the configuration.

| Option | Effect |
|--------|--------|
| `--config <FILE>` | Use this file. The checker does not look for a different file |
| `--no-config` | Use no file |

A relative path in the file starts at the directory of the file. A relative
path on the command line starts at the current directory.

### JSON

```jsonc
{
  "$schema": "https://unpkg.com/ste-lint/schema.json",
  "paths": ["docs", "README.md"],
  "termsFiles": ["technical-terms.txt"],
  "strict": true,
  "rules": { "LONG-DASH": "error", "STE-GR-7": "warning" }
}
```

The `$schema` key gives completion and validation in most editors. The
package also has the schema at `node_modules/ste-lint/schema.json`.

### TypeScript

```ts
import type { Config } from "ste-lint";

export default {
  paths: ["docs"],
  rules: { "STE-1.5": "error" },
} satisfies Config;
```

`import type` has no effect when Node runs the file. Thus the file operates
also when ste-lint is not in `node_modules`, for example with `npx`.

### JavaScript

```js
import { defineConfig } from "ste-lint";

export default defineConfig({
  paths: ["docs"],
});
```

`defineConfig` needs ste-lint in `node_modules`. Without it, use a JSDoc type:
`/** @type {import("ste-lint").Config} */`.

## Precedence

From the lowest to the highest:

1. The default values
2. The configuration file
3. The command line
4. Each `overrides` entry that matches the file, in sequence
5. Each `<!-- ste: disable ... -->` marker in the file

The dictionary comes from `--dictionary`, then `STE_LINT_DICTIONARY`, then the
`dictionary` key, then `ste-dictionary.tsv` in the current directory.
`--no-dictionary` has precedence over all of them. `"dictionary": false`
turns the dictionary off, but `--dictionary` and `STE_LINT_DICTIONARY` turn
it on again.

## The keys

| Key | Type | Default | Effect |
|-----|------|---------|--------|
| `dictionary` | string or `false` | `ste-dictionary.tsv` | The dictionary file. `false`: check with no dictionary |
| `paths` | string or array | `["."]` | The files and directories to check when the command line gives none |
| `exclude` | string or array | `[]` | Paths or globs that the checker does not read |
| `extensions` | string or array | `["md"]` | The file extensions to check in a directory |
| `skipDirs` | string or array | `[".*", "node_modules", "target"]` | Directory names, or globs of names, that the checker does not enter |
| `terms` | array | `[]` | Technical nouns and technical verbs |
| `termsFiles` | string or array | `[]` | Files of technical terms |
| `strict` | boolean | `false` | Rule STE-1.5 is an error |
| `voice` | boolean | `false` | Also report the passive voice with no agent |
| `procedural` | boolean | `false` | Each file is a procedure: the limit of rule 5.1 applies |
| `warningsAsErrors` | boolean | `false` | Give exit code 1 when only warnings occur |
| `quiet` | boolean | `false` | Print only the summary |
| `format` | string | `"text"` | `"text"`, `"json"`, or `"github"` |
| `limits` | object | | The limits of rules 5.1, 6.3, and 6.6 |
| `rules` | object | | The level of each rule |
| `words` | object | `{}` | Words that the project does not permit |
| `lists` | object | | Changes to the word lists of the rules |
| `overrides` | array | `[]` | Settings for some files |

A key with the value `null` is the same as no key. An unknown key stops the
checker with exit code 2. The message gives the correct keys.

### Paths and globs

`exclude` and `overrides[].files` accept two forms:

- A path with no `*` and no `?`. It matches the file, or each file in the
  directory.
- A glob. `*` and `?` match in one path segment. `**` matches zero or more
  segments.

```json
{ "exclude": ["docs/legacy", "**/CHANGELOG.md", "docs/*.draft.md"] }
```

A file that the command line names is always checked, whatever its
extension. `exclude` applies to it.

### Technical terms

Rules 1.5 and 1.12 permit the technical nouns and the technical verbs of your
subject field. Give them in `terms`, or in a file of `termsFiles`. The checker
also accepts each term with an added "s". A term can have more than one word.

```json
{ "terms": ["firmware", "pull request"], "termsFiles": ["technical-terms.txt"] }
```

A terms file has one term on each line. A `#` starts a comment.

### `limits`

| Key | Default | Rule |
|-----|---------|------|
| `proceduralWords` | 20 | 5.1: the maximum words in a procedural sentence |
| `descriptiveWords` | 25 | 6.3: the maximum words in a descriptive sentence |
| `paragraphSentences` | 6 | 6.6: the maximum sentences in a paragraph |

### `rules`

Each key is a rule. Each value is a level: `"off"`, `"warning"`, or `"error"`.
The checker also accepts `"warn"`, `0`, `1`, `2`, and `false`.

```json
{ "rules": { "STE-1.5": "error", "GR-7": "off", "LONG-DASH": "error" } }
```

The `STE-` prefix is optional, and the case has no effect. `ste-lint
--list-rules` gives each rule.

| Rule | Default | Subject |
|------|---------|---------|
| `STE-1.1` | error | The dictionary has no approval for the word |
| `STE-1.5` | warning | The word is not in the dictionary |
| `STE-1.6` | warning | A technical noun as a verb |
| `STE-1.14` | error | British English spelling |
| `STE-3.4` | error | An auxiliary verb makes a tense that is not approved |
| `STE-3.5` | error | A progressive tense |
| `STE-3.6` | error | The passive voice with a known agent. With `voice`, also a warning for the passive voice with no agent |
| `STE-4.2` | error | A contraction |
| `STE-5.1` | error | A procedural sentence that is too long |
| `STE-6.3` | error | A descriptive sentence that is too long |
| `STE-6.6` | error | A paragraph with too many sentences |
| `STE-8.1` | error | A semicolon |
| `STE-GR-6` | error | A Latin abbreviation |
| `STE-GR-7` | error | Language that is not gender neutral |
| `LONG-DASH` | off | A long dash (U+2014) |
| `WORD` | error | A word of the `words` key |

A level that you set replaces the default level for each report of the rule.
Thus `"STE-3.6": "warning"` makes the two forms of the passive voice warnings.

### `words`

The words and phrases that your project does not permit, and the text to use.
The checker reports them with rule `WORD`. This rule has precedence over the
dictionary. Thus it can forbid an approved word. A key can have two or three
words.

```json
{ "words": { "click": "select", "in order to": "to", "simply": "" } }
```

An empty replacement gives a message with no replacement.

### `lists`

The checker has four word lists. Each list accepts changes, or a full list
that replaces the default list.

| List | Rule | Form of the full list |
|------|------|-----------------------|
| `contractions` | 4.2 | An array of words |
| `gendered` | GR-7 | An array of words |
| `latin` | GR-6 | An object: the abbreviation, then the words to use |
| `spelling` | 1.14 | An object: the British spelling, then the American spelling |

```json
{
  "lists": {
    "contractions": { "remove": ["cannot"] },
    "gendered": { "add": ["chairman"], "remove": ["man"] },
    "latin": { "add": { "et al.": "and others" } },
    "spelling": { "grey": "gray", "colour": "color" }
  }
}
```

The checker removes each period from a Latin abbreviation before the
comparison. Thus `"e.g."` and `"eg"` are the same key. `--print-config` gives
each full list.

### `overrides`

Each entry gives settings for the files that its `files` patterns match. Each
matching entry applies, in sequence. An entry accepts `files`, `procedural`,
`voice`, `limits`, and `rules`.

```json
{
  "overrides": [
    { "files": ["docs/procedures/**"], "procedural": true },
    { "files": ["**/CHANGELOG.md"], "rules": { "STE-1.5": "off", "STE-6.3": "off" } },
    { "files": ["docs/reference/**"], "limits": { "descriptiveWords": 30 } }
  ]
}
```

## Markers in the Markdown

| Marker | Effect |
|--------|--------|
| `<!-- ste: procedural -->` | The file is a procedure |
| `<!-- ste: disable STE-1.5, GR-7 -->` | The rules are off for the full file |
| `<!-- ste: ignore -->` ... `<!-- ste: end-ignore -->` | The checker does not read the lines between the two markers |

Each marker must start its line. Thus a marker in inline code is text.

## The report formats

| Format | Output |
|--------|--------|
| `text` | One report on two lines for each finding, then a summary |
| `json` | One JSON object: `files`, `dictionary`, `errors`, `warnings`, and `findings` |
| `github` | One GitHub Actions workflow command for each finding, then a summary |

Each finding in the `json` format has `file`, `line`, `severity`, `rule`,
`message`, and `excerpt`:

```json
{
  "files": 1,
  "dictionary": true,
  "errors": 1,
  "warnings": 0,
  "findings": [
    {
      "excerpt": "Utilize",
      "file": "docs/install.md",
      "line": 3,
      "message": "\"Utilize\" is not approved, use: USE",
      "rule": "STE-1.1",
      "severity": "error"
    }
  ]
}
```

`quiet` has no effect on the `json` format.

## All options of the command line

| Option | Key |
|--------|-----|
| `--config <FILE>` | |
| `--no-config` | |
| `--print-config` | |
| `--list-rules` | |
| `--dictionary <FILE>` | `dictionary` |
| `--no-dictionary` | `"dictionary": false` |
| `--terms <FILE>` (repeat for more) | `termsFiles` |
| `--rule <RULE>=<LEVEL>` (repeat for more) | `rules` |
| `--strict` | `strict` |
| `--voice` | `voice` |
| `--no-long-dash` | `rules: { "LONG-DASH": "error" }` |
| `--procedural` | `procedural` |
| `--warnings-as-errors` | `warningsAsErrors` |
| `--file <FILE>` (repeat for more) | `paths` |
| `--exclude <PATH>` (repeat for more) | `exclude` |
| `--format <FORMAT>` | `format` |
| `--quiet` | `quiet` |
| `--stats` | |

An `--exclude` or a `--terms` on the command line adds to the configuration.
A path or a `--file` on the command line replaces `paths`.
