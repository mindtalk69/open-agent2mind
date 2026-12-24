# The scope rule in Rattle

An experiment. A small, separate checker reads a brief and the names of the changed files, and accepts or rejects.
Its proof says that it never accepts a change with a file that the brief doesn't list.

It isn't part of the app, nothing calls it, and it must not decide merges.
[Rattle](https://github.com/anthropics/rattle) is an unmaintained research preview, which its authors don't recommend for production.

## Use

    { cat brief.md; printf '\0'; git diff --no-renames --name-only BASE HEAD; } | bazel-bin/scope_check

| Exit status | Meaning |
|---|---|
| 0 | Accepted: at least one file changed, and the brief lists every changed file |
| 1 | Rejected: at least one changed file isn't listed |
| 2 | Error: no zero byte in the input, no changed file, or a failed read |

## What is proved

The statement is `specs.Exits` in [`specs/Lib.antt`](specs/Lib.antt), which is the file to review. For every input:

- With status 0, the input was a brief, a zero byte and a list of names. The brief lists every name, and there is at least one.
- With status 1, some name in the input isn't listed.
- With status 0 or 1, the program had read its input to the end.
- It makes no system calls of its own except reads of its standard input.

It never panics, and every function but `read_all` and `main` is proved to end. Those two aren't, since a read may block.
[`proofs/Meaning.antt`](proofs/Meaning.antt) checks that the statement says what we want, for example that an empty brief accepts no change.

The build with proofs passed on 24 December 2026, with Rattle at commit 3237c14, and it used no axioms.
The proved program also gave the expected status on all 3,170 cases below.

Four deliberately broken versions were each refused by the quick trial: one that accepts an unlisted file, one that reads any `- ` item as a listed file, one that stops after the first name, and one that accepts after a failed read.

## What is only assumed

- **The list of changed files is right.** The program can't know if a name is missing from its input, or if `git` quoted an unusual one.
- **The definitions in `specs/` mean what a reader expects.** The comparison below tests this, and doesn't prove it.
- **Rattle's trusted base**: AnTT, the front end, the models of x86 and Linux, the build, and the `rattle` executable itself. [Its threat model](https://github.com/anthropics/rattle/blob/main/rattle/docs/THREAT_MODEL.md) has known holes.
- **Our `rattle` executable is the second stage of the bootstrap.** We skipped the later stages, which rebuild the compiler with itself and check that the result is the same.
- **Running out of stack or heap** can still abort the program. The shell reports that as another status, not as 0.

## Where it differs from the Rust gate

`compare/` runs both on 3,170 cases, which include the task files of both repositories. "Old" is `gate/scope.rs` before pull request 5, which this rule was first modelled on, and "new" is the version on `main` since then (9119be6).

| Difference | Cases, old | Cases, new |
|---|---|---|
| Rust accepts a brief that lists no files, and the model doesn't | 619 | 0 |
| Only a `- Files:` bullet names files, which the model doesn't read. Rust accepts 14 of them | n/a | 31 |
| Rust also trims spaces outside ASCII, such as a no-break space | 2 | 2 |
| The brief isn't UTF-8, which the model doesn't mind | 1, both accept | 1, only the model accepts |

In the other cases, both list the same names and give the same answer. There are more differences by design:

- With no changed files, the program gives an error.
- A brief can't contain a zero byte.
- Only the scope rule is modelled, and not the checks for deleted or skipped tests.

The proof is about the program in `src/main.rt`. It says nothing about the Rust code.

## Build

On x86-64 Linux, with Bazel 9.3.1 and a Rattle checkout whose compiler is already bootstrapped. Put the checkout's path in `MODULE.bazel`.

    bazel run :scope_check.dev    # A quick trial, without a verdict
    bazel build :scope_check      # The verdict, which also checks the standard library's proofs

To compare again:

    python3 compare/cases.py ...                                # See its first lines
    compare/compare.sh CASES MODEL ../../crates/a2m-dispatch/src/gate/scope.rs --fail-closed
    python3 compare/program.py bazel-bin/scope_check CASES MODEL
