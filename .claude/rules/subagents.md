# Subagents and parallel work

- One agent writes the tests and the code of a request. The agents of `.claude/agents/` only help it: `scout` searches, `test-runner` runs the long checks, `reviewer` reviews, and compares the screens with the mock-up, before the pull request. The `production-flow` skill says when. They work in the same checkout and change nothing: the rules below, for subagents that write code, do not concern them.
- A subagent in its own worktree starts from a warm build: clone a compiled `target/` into its worktree before it starts, with `cp -c -R <warm worktree>/target <new worktree>/target` (an APFS clone: instant, no extra disk until files change). Never let it build GPUI from scratch.
- At most two or three subagents build Rust at the same time; queue the others.
- While working, a subagent runs targeted tests (`cargo test -p <crate> --test <name>`); it runs `just check` once, before it reports. The coordinating session runs the final `just check` after merging.
- After merging a subagent's work, delete its worktree's `target/` (by hand: the safety hook blocks `rm -rf` there), then the worktree when it is no longer needed.
- Subagents do not commit; the coordinating session merges their changes and commits them on the branch of the request. Merging into `main` waits for the user's yes.
