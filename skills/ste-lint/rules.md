# Fixes for each ste-lint rule

Find the `rule` of the finding below. Each entry gives the fix and an example.
The "After" examples pass ste-lint. A STE-1.5 warning on a technical noun
(`valve`, `server`) is expected: those words go in `terms`.

## STE-1.1 — the word is not approved

Replace it with the word after `use:`. Change the sentence if the grammar
needs it.

| Before | After |
|--------|-------|
| Utilize the tool. | Use the tool. |
| Ensure that the valve is open. | Make sure that the valve is open. |
| Prior to the test, remove the cap. | Before the test, remove the cap. |
| The app will shut down the server. | The app will stop the server. |

If the word is a technical noun or technical verb of the subject (not a
general word), it may belong in `terms` instead. Ask the user first.

## STE-1.5 — the word is not in the dictionary (warning, or error with `strict`)

Decide which kind of word it is:

- **Technical noun or verb of the field** (a product name, `firmware`,
  `endpoint`, `repository`, `shader`): suggest adding it to `terms`. Ask the
  user before you change the config.
- **General word** (`leverage`, `seamless`, `robust`, `easily`): rewrite with
  approved words. "The API is robust" → "The API operates correctly when the
  input is incorrect."

## STE-1.6 — a technical noun used as a verb (warning)

The word is approved only as a noun. Use an approved verb with the noun.

| Before | After |
|--------|-------|
| Force the door. | Push the door with force. |
| Do not oil the bearing. | Do not apply oil to the bearing. |

## STE-1.14 — British spelling

Use the spelling in the message: colour → color, initialise → initialize.

## STE-3.4 — a tense that is not approved

Use the simple present or the simple past.

| Before | After |
|--------|-------|
| The server has sent the data. | The server sent the data. |
| You have installed the app. | You installed the app. |

## STE-3.5 — a progressive tense

| Before | After |
|--------|-------|
| The server is sending the data. | The server sends the data. |
| The engine was running. | The engine operated. |

## STE-3.6 — the passive voice

Make the agent the subject.

| Before | After |
|--------|-------|
| The data is sent by the server. | The server sends the data. |
| The valve was opened by the operator. | The operator opened the valve. |

The warning form (only with `voice`) has no agent. If the agent is unknown or
not important in a description, the passive voice is permitted. In a
procedure, write an instruction: "The cover must be removed" → "Remove the
cover."

## STE-4.2 — a contraction

Write the words in full: don't → do not, it's → it is, can't → can not.
Note: STE writes "can not" as two words, and `cannot` is in the list.

## STE-5.1 / STE-6.3 — the sentence is too long

Limits: 20 words in a procedure, 25 in a description. Split the sentence.
Put a series in a list.

Before (one sentence of 29 words):
> Open the access panel on the left side of the unit and set the lever to
> position B, then close the panel so that the unit can start again.

After:
> 1. Open the access panel on the left side of the unit.
> 2. Set the lever to position B.
> 3. Close the panel. The unit can then start again.

## STE-6.6 — the paragraph has too many sentences

More than six sentences. Divide the paragraph at a change of topic, or put
the steps or items in a list.

## STE-8.1 — a semicolon

Write two sentences.

"The cache is full; the server stops." → "The cache is full. The server stops."

## STE-GR-6 — a Latin abbreviation

e.g. → for example, i.e. → that is, etc. → and so on, vs. → compared to,
cf. → refer to, approx. / ca. → approximately.

## STE-GR-7 — language that is not gender neutral

Use a role noun, the plural, or "you" in an instruction.

| Before | After |
|--------|-------|
| The operator cleans his tools. | The operator cleans the tools. |
| Each technician must read the procedure before he starts. | Technicians must read the procedure before they start the work. |
| manpower | personnel, the number of persons |

## LONG-DASH — a long dash (only when the config enables it)

Write two sentences, or use a colon.

"The sketch closes — the extrude starts." → "The sketch closes. Then the
extrude starts."

## WORD — a word that this project does not permit

The project config (`words`) forbids it. Use the replacement after `use:`.
With no replacement, remove the word or write the sentence again.
