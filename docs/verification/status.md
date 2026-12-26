# Project status

`specknit status` says where a project stands and what to do next, without knowing the other commands. `specknit explain` does the same
for one requirement. Both only read and exit with `0` whatever they find. The [gate](gate.md) gives the verdict.

*Since 0.4.0.*

```sh
specknit status
specknit explain auth/fr-001
```

## The whole project

`specknit status` has three parts:

- **Numbers.** How many requirements there are, and how many of them are implemented, verified by passed tests, and reviewed. They are those
  of `specknit gate` and `specknit matrix`. Requirements that need no code or no test are counted apart. Without a usable report of a test
  run, the number of verified ones is `?` and not zero.
- **Problems.** Each kind with its number and the command that shows the details. What the [policy](policies.md) only warns about is counted apart.
- **Next steps.** The commands for the problems, those for what could not be evaluated first.

It also counts requirements whose text changed at the same revision since `origin/main`, as [`specknit review`](../guides/changes.md#review-a-change)
does, because the trace is green in this case. `--base` names another revision. Without `origin/main`, the output says that this is unknown.

## One requirement

`specknit explain` shows the text, the design, the code, the tests, the dependencies and the decisions of a requirement, and then the state of each
check of the gate. Every state has a reason with its file and line, also a good one, one that no setting asks for, and an exemption from the policy. The last line says
how the requirement changed since the base.

[`specknit query`](../concepts/dependencies.md) answers for many requirements or a file, and follows their links. It does not evaluate anything.

`--json` has the same content with a `version`, for both commands.
