---
name: production-flow
description: Take a request of the user from its analysis to its pull request - specification, mock-up, tests, code, comparison of the screens with the mock-up, local review, pull request. Use for every new feature, change of behaviour or bug fix in Saga, before writing any code.
---

# From a request to a pull request

One main agent keeps the request from beginning to end, tests and code included. It calls the agents of `.claude/agents/` for the side jobs named below, and nobody else. When a session does not list them, start a general agent on the model named in the file, and tell it to read `.claude/agents/<name>.md` and follow it. A tool without agents does these jobs itself, but for the review: ask the user to open a new session, and give them the text to paste there (the path of `reviewer.md`, the specification, the base, the pictures). Where the models named here do not exist, take the closest in strength.

## Choose the path

- **Short path**, steps 3 to 7: a bug whose right behaviour is known, even when it touches the data of a tree, or a small change to something that exists. Say in one line what you take the request to mean, and start.
- **Full path**, steps 1 to 7: a new feature, a new screen or one arranged differently, a change to what is written in a tree or to a file format, or a request that can be read in several ways.

When in doubt, or when a short path turns out larger than it looked, take the full path and tell the user. A Gramps unit follows the `port-unit` skill for steps 1 to 4, then steps 5 to 7 here.

For a contributor other than the maintainer, the issue replaces the specification in every step below, and the maintainer's agreement on the issue replaces the approval. If they change a feature that has a specification, the maintainer updates it.

## Steps

1. **Analyse.** Read the code concerned, `port/notes.md` and the open issues; send `scout` when the answer is spread over many files. Look in `docs/specs/` for the specification of this screen or feature: change it if there is one, otherwise copy [spec-template.md](spec-template.md) to `docs/specs/<subject>.md` (make the folder if needed) and fill it in, in French, on one page if possible. Ask the user only what the code and the notes cannot answer, all in one go.
   A specification belongs to a screen or a feature (`ecran-media.md`), not to a request, and describes what Saga does once the request is done:
   - Rewrite what changes in place, and remove what no longer holds, criteria included. Never add a second file for the same subject, nor a list of corrections at the end. Git keeps the old text.
   - Add one line to "Évolutions": the date, what changes and why. The pull request is not named there: its number comes too late, and writing it would run the pipeline again; `git log` on the file finds it.
   - A feature older than these specifications gets its own the first time a request changes it: describe what it does today, limited to the part concerned, then the change.
   - On the short path, look for the specification too, and update it if the change makes it wrong or incomplete. Do not write a new one for a small change.
2. **Draw the mock-up**, only when what users see changes: an invented family, light and dark themes if the colours change. Make it an artifact when the tool has them, otherwise an HTML page, with one board per state. Link it in the specification, and keep a picture of each board where the session that codes will find it (the shared folder of the project, if there is one).

   **The user approves the specification and the mock-up together, once.** Write no code before. Ask for it in the conversation, in a message that can be read on a phone, without opening a file or Git:
   - a table "Aujourd'hui / Après" with only what changes, in the words of the screen (for a new feature, what it will do);
   - what does not change, in one line;
   - the mock-up, beside a picture of the screen as it is today;
   - what they have to decide, each with a recommendation;
   - for those who want more, a link to the whole specification on the pushed branch, and one to GitHub's comparison (`compare/main...<branch>`), which needs no pull request.

   After a remark, show again only the point that changed. What they change goes back into the specification, which then says "Validée" with the date. For an existing screen, start from a picture of it as it is today, taken on the temporary profile and invented tree of step 5; the link to the new mock-up replaces the old one. If the work later shows that an approved point must change, ask again for that point alone.
3. **Write the tests** from the acceptance criteria that are new or changed, or the test that reproduces the bug. Add the signatures and empty bodies they need to compile, run them, and see them fail on what they assert. A criterion that no test can check is checked by eye in the application: say so in the specification, or in the pull request on the short path.
4. **Write the code** until these tests pass. While working, build and test only what changed (`cargo test -p <crate> --test <name>`): no workspace clippy, no tests of other crates. Update the guide and the changelog in both languages when users see the change (`.claude/rules/writing.md`).
5. **Compare the screens with the mock-up**, when there is one.
   1. Build the application (`cargo build -p saga-app`, not the one `cargo test` builds) and open it in the state each board of the mock-up shows. **Never on the user's own profile**: set `SAGAHOME` and `XDG_CACHE_HOME` to new temporary folders and give the invented tree as an argument. Otherwise Saga lists, or opens, their real trees, and clears old copies of shared trees from their cache, which `SAGAHOME` does not move. On a machine without a screen, Xvfb gives one.
   2. Take a picture of each state, in the size and language of its board, and one of the board itself. Keep the pairs outside the repository.
   3. Look at each pair: what is there or missing, texts, order, alignment, spacing, sizes, colours, and the states the mock-up shows (empty, chosen, several ticked). Then try what a picture does not show: clicks, a narrow window, long names, the other language and the other theme.
   4. Fix each difference. What GPUI cannot do, or what is better otherwise, is a deviation: list it for the user with its picture, never pass it over in silence.

   Without a mock-up, a change of what users see is still looked at once in the running application, with the same temporary profile. In both cases, name the states and clicks you could not reach as "not checked", instead of calling the screens checked.
6. **Review locally, before any pull request.**
   1. Commit on the branch of the request: it needs no approval of its own. Pushing it to keep the work safe starts no pipeline as long as it has no pull request.
   2. Call `reviewer` with the path of the specification (or the request, on the short path) and the base, `origin/main` after a fetch, and the pairs of pictures of step 5 with the deviations you know of. Do not tell it what you think of the code. Ask for the `fable` model when the change writes, merges, deletes, imports, exports or shares the data of a tree, or decides what is private; otherwise leave its own model.
   3. Check each finding in the code, then fix it, with a test when it is a bug, or note why it is not one. If the fixes are more than small ones, have those fixes alone reviewed once more. Two reviews at most: what is still open after that goes to the user.
   4. If a fix changed a screen, take its picture again. Run `just check` once, on the final code; `test-runner` can do it. `just` stops at the first failure: run the checks after it too. If something fails, fix it, then run again only what failed and what the fix can have broken: formatting, clippy and the targeted tests of the crates it changed, and the Python checks. Say in the pull request what could not run.
7. **Open the pull request** once the last fixes are committed and pushed, ready for review, with the headings of `.github/pull_request_template.md`, a link to the specification, and what the review found and changed. Continuous integration then checks it once on a clean machine. Give the user the link, what to try and, when there is a mock-up, the pictures beside it with the deviations left. **Merging waits for their yes.** Once merged, remove the worktree and the `target/` made for it.

## Keep it honest

- The specification and the pull request are public: no personal data, no name from a real tree, not even in an example.
- Never skip the review because the change looks simple; on the short path, it is only shorter.
- An agent starts from nothing and returns a summary: give it paths and the question, and check what a decision rests on.
