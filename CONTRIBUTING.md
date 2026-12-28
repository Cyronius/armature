# Contributing to Armature

Armature is an unofficial fork of Servo, developed with AI coding agents. Servo does not accept AI-generated
contributions, so do not send work from this repository to Servo.

[AGENTS.md](AGENTS.md) has the build and test commands, the structure of the code and the code conventions. They apply
to people and to agents.

## Commit messages

Use [Conventional Commits](https://www.conventionalcommits.org/en/v1.0.0/):

```
type(scope): summary

Why the change is necessary, when the summary does not say it.
```

- Types: `feat`, `fix`, `perf`, `refactor`, `docs`, `test`, `build`, `ci`, `chore`, `revert`.
- The scope is the component, such as `script`, `layout`, `net`, `servoshell` or `stylo`. Leave it out when none fits.
- The summary is an imperative phrase in lower case, without a full stop.
- A change that breaks an API has `!` before the colon and a `BREAKING CHANGE:` footer.
- Every commit must build. Put updates of web-platform-tests expectations in their own `test(wpt):` commit.

Examples:

```
feat(servoshell): keep pages in their own processes
fix(layout): include the scroll position in a cached tree
docs: describe the shell API for tab groups
```

Commits before 28 December 2026 use an older form (`component: Summary`).

## Before a pull request

- Build with `./mach build --release`. Run `./mach fmt` and `./mach test-tidy`.
- Run the web-platform-tests that the change touches, and record the results as AGENTS.md describes.
- Report defects and ideas in the [issue tracker](https://github.com/Cyronius/armature/issues).
