---
name: ste-lint
description: Write, rewrite, or fix Markdown documentation in ASD-STE100 Simplified Technical English (STE) and check it with the ste-lint CLI. Use when the user asks for STE, Simplified Technical English, ASD-STE100, controlled language, "plain technical English", or to run or fix ste-lint findings, or when the project has a .stelintrc*, ste-lint.config.*, or a "ste-lint" key in package.json and you edit its Markdown docs. Also covers configuring ste-lint (rules, terms, overrides).
---

# ste-lint: write and fix Simplified Technical English

ste-lint checks Markdown against ASD-STE100 Issue 9. Your job is to make the
text pass **by rewriting it**, not by loosening the configuration.

## The loop

1. Check the setup once: run step 2. Exit 2 with "needs the ASD-STE100
   dictionary" means no dictionary file. Then:
   - Tell the user that the full check needs `npx ste-lint extract <spec.pdf>`
     with their own copy of the spec. ASD gives it free on request. It is ASD
     copyright: never commit it, never try to download or reconstruct it.
   - Meanwhile, continue with `--no-dictionary`. That skips rules 1.1, 1.5 and
     1.6 (approved words) and keeps the grammar rules. Say clearly in your
     summary that approved words were **not** checked. The JSON report shows
     `"dictionary": false` in this mode.
   - Without a dictionary, choose words yourself from what you know of the
     STE approved vocabulary, and prefer short common verbs (use, make sure,
     do, show, start, stop, remove, install).
2. Lint the files you touched, as JSON:
   ```sh
   npx ste-lint --format json docs/install.md
   ```
3. Fix errors first, then warnings. Use [rules.md](rules.md) for the fix of
   each rule ID.
4. Re-run step 2. A rewritten sentence can produce new findings. Repeat until
   `errors` is 0 (and `warnings` is 0 if the config sets `warningsAsErrors`).

For a first pass on a large, messy file, hide the unknown-word noise:
`--rule 1.5=off`. Turn it back on before you finish.

## Reading a finding

```json
{ "file": "docs/install.md", "line": 3, "severity": "error",
  "rule": "STE-1.1", "message": "\"Utilize\" is not approved, use: USE", "excerpt": "Utilize" }
```

- `line` is the **first line of the block** (paragraph, list item, heading,
  table cell), not always the word's line. Search the block for `excerpt`.
- `use: X` gives the approved replacement in capitals (a dictionary
  headword). Write it in normal case and inflect it to fit: `USE` →
  "uses", "used".
- Several alternatives (`use: A, B`) mean pick the one that keeps the
  meaning. `use: no approved alternative`, or a note in place of a word,
  means rewrite the sentence around a different approved verb or noun.

## Hard rules

- **Never** add `<!-- ste: disable ... -->`, a `rules` change, an
  `overrides` entry, or an `exclude` to make a check pass, unless the user
  asks. If you think a rule is wrong for a file, say so and ask.
- **Add to `terms` only real technical nouns or verbs of the subject**
  (product names, `firmware`, `endpoint`, `sketch` in CAD). A general word
  (`utilize`, `ensure`, `leverage`, `easy`) is never a term: replace it.
  When you add terms, tell the user which ones and why.
- Keep the meaning. If the approved word changes the meaning, rewrite the
  whole sentence.
- Do not edit code blocks, inline code, URLs, or front matter. The checker
  skips them, and so should you.
- Do not reword text between `<!-- ste: ignore -->` and
  `<!-- ste: end-ignore -->`.

## Writing STE from scratch

- Procedures: one instruction per sentence, imperative verb first, at most
  20 words. Put the steps in a numbered list. Put a condition first: "If the
  light is red, stop the pump."
- Descriptions: at most 25 words per sentence, at most 6 sentences per
  paragraph. One topic per paragraph.
- Simple tenses only: simple present, simple past, simple future
  ("will"). No "has done", no "is doing".
- Active voice: "The server sends the data", not "The data is sent by the
  server".
- Keep articles ("the", "a") and "that": "Make sure that the cover is
  closed."
- No contractions, no semicolons, no "e.g.", "i.e.", "etc.", no gendered
  pronouns. American spelling.
- One word for one meaning, one term for one thing, in each document.
- Noun clusters of three words at most: "the pump inlet valve", not "the
  hydraulic pump inlet valve seal".
- No phrasal verbs ("set up", "carry out"): use "install", "do".

A file that is a procedure gets `<!-- ste: procedural -->` at the top (20-word
limit instead of 25). You may add that marker without asking, if the file is a
procedure.

## Configuring ste-lint

Only when the user asks. Start with `npx ste-lint init` (or `--ts`, `--js`).
The full key reference is `node_modules/ste-lint/docs/configuration.md`, or
`docs/configuration.md` in the ste-lint repository. Config files are found
in this order, from the current directory up to the git root: `package.json`
(`"ste-lint"` key), `.stelintrc`, `.stelintrc.{json,jsonc,js,mjs,cjs,ts,mts,cts}`,
`ste-lint.config.*`. Relative paths in a config file start at that file's
directory. `--print-config` needs no dictionary. Run it before
and after a change, and `--list-rules` for rule IDs. An unknown key exits 2
and lists the valid keys.

Common requests:

| Request | Config |
|---------|--------|
| Unknown words fail CI | `"strict": true` |
| Our own technical words | `"terms": ["..."]` or `"termsFiles": ["terms.txt"]` |
| Ban a house-style word | `"words": { "click": "select" }` |
| A folder of procedures | `"overrides": [{ "files": ["docs/howto/**"], "procedural": true }]` |
| Skip generated docs | `"exclude": ["docs/api/**"]` |
| Annotations in GitHub Actions | `"format": "github"` or `--format github` |
