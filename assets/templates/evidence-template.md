# Evidence

**Private**: this file stays in the analysis workspace. `specknit export` never takes it along.

**Studied application**: [NAME, VERSION AND WHERE IT WAS READ]

Where each requirement comes from, and who approved it. `/specknit-extract` adds the lines, and `specknit extract` shows what is
still open. Only a person approves or rejects.

| Requirement | Basis | Evidence | Flag | Decision | Reason | Decided by | Checked against |
|-------------|-------|----------|------|----------|--------|------------|-----------------|

- **Requirement**: the ID without a revision, such as `req:<group>/fr-001`. One line for each requirement.
- **Basis**: `observed` in the running application, `documented` by a document or a test, `inferred` from the code, or `unknown`.
  If the evidence is mixed, take the weakest basis that the text relies on.
- **Evidence**: files with lines, tests, documents or observations. Put paths and identifiers of the application in backticks,
  because `specknit export` refuses documents that contain them.
- **Flag**: `conflict`, `possible bug` or `assumption`, or empty.
- **Decision**: `open`, `approved` or `rejected`. Keep the line of a rejected candidate, so that nobody proposes it again.
- **Reason**: needed to approve something that is inferred, unknown or has a flag.
- **Decided by**: the person, with a date if you like.
- **Checked against**: the fingerprint that `specknit extract` shows. If the text changes, the requirement needs another look.
