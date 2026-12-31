# Saga and Gramps

Saga's core was ported from Gramps 6.0.8. Since 2026-12-31 Gramps is where Saga comes from, not the model it follows (user's decision, `port/notes.md`, M9).

- When in doubt about a behaviour, look in this order: what the user asked for or approved (the request, `docs/specs/`, `port/notes.md`), then what Saga does today and its tests, then what serves the users of Saga best. When the choice changes what is written in a tree, what an import or an export keeps, or what is private, or when a request can be read in several ways, ask the user. `upstream/gramps/` may give ideas; it settles nothing.
- A difference from Gramps needs no justification and no record. `port/notes.md` keeps the decisions and the pitfalls that a later reader could not guess from the code.
- Do not change what Saga does today only because the rule changed: a behaviour that came from Gramps stays until a request, a bug or an approved specification changes it.
- The formats shared with other programs keep their meaning: Gramps defines `.gramps`, and its standard defines GEDCOM. A tree goes from Gramps to Saga and back without loss.
- The tests that came from Gramps, ported or comparing with its recorded answers (`*_oracle.rs`), stay as a safety net. When Saga is meant to answer differently, change the answer expected in the test and say why there. When one fails and nobody wanted the change, it is a bug. New behaviour gets tests of Saga's own, not new comparisons with Gramps.
- No fix without a test that fails without it.
- An error that loses, exposes or misreads data is not kept in silence, wherever it comes from: tell the user and propose the correction.
- A module that came from Gramps keeps the header that names its Gramps file: the licence asks for that credit. New code needs none.
- Never modify `upstream/`. Recreate it with `just fetch-upstream`.
