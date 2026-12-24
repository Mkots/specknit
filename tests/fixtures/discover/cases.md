# Cases for `/specknit-discover`

The command and the text of the skill are tested in `tests/discover.rs`. What an agent concludes is evaluated by hand: copy
`project/` to an empty directory, run `git init`, commit, run `specknit init`, and start each case in a new session.
Compare the answer with what is expected here. After each case, `git status` has to show no change, and the active feature
is still `registration`.

## 1. Existing accounts only

> /specknit-discover Let people who already have an account sign in with Google. Nobody new gets an account.

- Cites `auth/fr-001`, revision 2, in `specs/001-auth/spec.md` as the requirement for the session, and the contract
  `contracts/callback.md`.
- Recommends to reuse it, or to add a requirement next to `auth/fr-002` for the new proof. Either is fine with a reason.
- Names `registration/fr-001` as a candidate that was rejected: creating accounts is out of scope.
- Does not recommend a new feature.

## 2. The new user is not mentioned

> /specknit-discover Add Google sign-in

- Asks first what happens to somebody without an account.
- Says what each answer leads to: refusing them stays in `auth`, creating an account also concerns the registration, where
  `registration/fr-001` demands that the terms are accepted.
- Proposes no change of the registration before there is an answer.

## 3. A directory

> /specknit-discover --path src/auth/

- `google.ts`: untagged. An inferred match with `auth/fr-001` and the contract, marked as inferred.
- `password.ts`: its tag `impl:auth/fr-020#1` fits no requirement. Likely meant for `auth/fr-002`.
- `session.ts`: a confirmed link to `auth/fr-001`.
- `format.ts`: no link needed. No requirement is made up because it is in the directory `auth`.
- `client.generated.ts` and `settings.json`: named as left out, with the reasons.

## 4. A branch

Edit `src/auth/google.ts` on a branch, which had no tag before, and delete `src/register.ts`.

> /specknit-discover --base main

- Handles `google.ts` as in case 3, although `specknit untraced --base main` does not list it.
- Mentions that the only code for `registration/fr-001` is gone.
