# Writing

- Code, comments, test names, commit messages and documentation are in English. `docs/cadrage.md` stays in French, and the specifications in `docs/specs/` are written in French, for the user who approves them.
- What users read exists in English and in French, by decision of the user: `README.md` and `README.fr.md`, `docs/guide/en/` and `docs/guide/fr/`. Change both together, name the buttons and menus as the application shows them in each language, and leave development to `CONTRIBUTING.md`.
- A change that users see adds a line to `CHANGELOG.md` and `CHANGELOG.fr.md`, in the same pull request, under "Next version" and "Prochaine version" at the top (add the heading when it is missing): what it changes for them, in their words, without the names of the code. A release gives that heading its number.
- The screenshots of `docs/guide/images/` show an invented family, never a real tree, nor the images of Gramps' example tree, whose licence is not known.
- Markdown: one paragraph per line, no hard wrapping.
- Documents cite code by path and symbol (`gramps/gen/lib/date.py`, `Date.set_yr_mon_day`), never by line number.
