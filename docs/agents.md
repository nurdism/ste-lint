# ste-lint for AI agents

This document tells how to connect ste-lint to an AI coding agent, so that
the agent writes documentation in ASD-STE100 Simplified Technical English.
For the work of the agent on the text, use the skill in `skills/ste-lint/`.

## 1. Install the skill

The npm package holds the skill. Copy it to the skill directory of your
agent:

```sh
npm install --save-dev ste-lint
cp -r node_modules/ste-lint/skills/ste-lint .claude/skills/   # Claude Code, this project
cp -r node_modules/ste-lint/skills/ste-lint ~/.claude/skills/  # Claude Code, all projects
```

Other agents that read `SKILL.md` files use the same directory, in their own
skill path.

## 2. Tell the agent about the project

Put these lines in the `AGENTS.md` or `CLAUDE.md` of your project:

```markdown
## Documentation style

The Markdown documentation obeys ASD-STE100 Simplified Technical English.
After you change a Markdown file, run `npx ste-lint --format json <file>` and
correct each finding. Use the ste-lint skill. Do not turn a rule off, and do
not add a word to the technical terms, to make the check pass. Ask first.
```

## 3. Give the agent the dictionary

The checker needs the dictionary file. Make it one time. Without a PDF,
`ste-lint extract` downloads the specification from asd-ste100.org. Then give its path in `STE_LINT_DICTIONARY`, or in the
`dictionary` key of the configuration.

```sh
npx ste-lint extract -o ~/.config/ste-lint/dictionary.tsv
export STE_LINT_DICTIONARY=~/.config/ste-lint/dictionary.tsv
```

Do not let the agent commit the dictionary. ASD owns its copyright.

Without the specification, the agent can use `--no-dictionary`. Then the
checker applies all rules but 1.1, 1.5, and 1.6. The agent must then tell the
user that no check of the approved words occurred. In the JSON report,
`"dictionary": false` shows this condition.

## 4. Optional: a check after each edit

A Claude Code hook can run the checker after each change to a Markdown file.
Exit code 2 of a `PostToolUse` hook sends the report back to the agent. Put
this in `.claude/settings.json`:

```json
{
  "hooks": {
    "PostToolUse": [
      {
        "matcher": "Edit|Write|MultiEdit",
        "hooks": [
          {
            "type": "command",
            "command": "f=$(jq -r '.tool_input.file_path // empty'); case \"$f\" in *.md) npx --no-install ste-lint --quiet \"$f\" >/dev/null || { npx --no-install ste-lint \"$f\" >&2; exit 2; } ;; esac"
          }
        ]
      }
    ]
  }
}
```

The hook needs `jq`, and ste-lint in `node_modules`.

## What the agent gets from the checker

### The exit code

| Code | Meaning |
|------|---------|
| 0 | No error. With `warningsAsErrors`, also no warning |
| 1 | One or more errors |
| 2 | The checker can not start: no dictionary (without `--no-dictionary`), a bad configuration, or no Markdown file |

With exit code 2, the checker writes the cause on stderr. Correct the cause.
Do not run the check again with the same input.

### The JSON report

`--format json` gives one JSON object on stdout:

```json
{
  "files": 2,
  "dictionary": true,
  "errors": 1,
  "warnings": 1,
  "findings": [
    {
      "file": "docs/install.md",
      "line": 3,
      "severity": "error",
      "rule": "STE-1.1",
      "message": "\"Utilize\" is not approved, use: USE",
      "excerpt": "Utilize"
    }
  ]
}
```

- `line` is the first line of the paragraph, the list item, the heading, or
  the table cell. It is not always the line of the word. Find the `excerpt`
  in the block that starts on that line.
- `rule` is an identifier of `ste-lint --list-rules`.
- For `STE-1.1` and `WORD`, the text after `use:` is the replacement. The
  dictionary gives it in capital letters. Write it in the case of the
  sentence.

### Commands that help an agent

| Command | Use |
|---------|-----|
| `ste-lint --print-config` | The configuration that applies, as JSON. Use it before you change the configuration |
| `ste-lint --list-rules` | Each rule, its default level, and its subject |
| `ste-lint --format json <file>` | The findings of one file |
| `ste-lint --rule 1.5=off <file>` | Only the errors, with no unknown-word warnings, for a first pass |

## Rules for the agent

1. Correct the text. Do not change the configuration to make the check pass.
2. Add a word to `terms` only when it is a technical noun or a technical verb
   of the subject field. A general word that is not approved is never a
   technical term.
3. Keep the meaning. When the approved word does not give the same meaning,
   write the sentence again with different words.
4. Do not change code blocks, inline code, link targets, or front matter. The
   checker does not read them.
5. Run the check again after each set of changes. A new sentence can have new
   findings.
