#!/usr/bin/env python3
"""Write a synthetic GEDCOM family tree for the size check of stage 5.

The tree is made up: names drawn from short lists, dates and places at random, with a fixed seed, so two runs write the same file. With the default sizes it holds 100,000 people and, once imported, about 1,000,000 objects (people, families, events, places, sources, citations, notes, repositories).

Usage: python3 port/tools/synthetic-tree.py [OUT.ged] [PEOPLE]

The file goes to `private/synthetic/tree.ged` unless OUT is given: it is never a fixture of the repository.
"""

import os
import random
import sys

GIVEN_M = ["Adam", "Bastien", "Cyril", "Denis", "Emile", "Fabien", "Gaston", "Henri", "Igor", "Jules", "Karl", "Louis", "Marc", "Noel", "Oscar", "Paul"]
GIVEN_F = ["Alice", "Berthe", "Claire", "Diane", "Elise", "Flore", "Gisele", "Helene", "Ines", "Jeanne", "Lea", "Marie", "Nina", "Odile", "Paule", "Rose"]
SURNAMES = [f"Surname{i:04d}" for i in range(3000)]
MONTHS = ["JAN", "FEB", "MAR", "APR", "MAY", "JUN", "JUL", "AUG", "SEP", "OCT", "NOV", "DEC"]


def date(rng, year):
    return f"{rng.randint(1, 28)} {rng.choice(MONTHS)} {year}"


def main():
    out = sys.argv[1] if len(sys.argv) > 1 else os.path.join("private", "synthetic", "tree.ged")
    people = int(sys.argv[2]) if len(sys.argv) > 2 else 100_000
    families = people * 45 // 100
    places = people // 5
    sources = max(people // 50, 1)
    repos = max(people // 2000, 1)
    rng = random.Random(1775692800)
    os.makedirs(os.path.dirname(out) or ".", exist_ok=True)
    place_names = [f"Town{i:05d}, County{i % 400:03d}, Country{i % 20:02d}" for i in range(places)]

    # Each person is a child of at most one family, a spouse in at most one.
    famc = {}
    for child in range(3, people):
        family = child // 3
        if family < families:
            famc[child] = family
    children = {}
    for child, family in famc.items():
        children.setdefault(family, []).append(child)
    fams = {}
    for family in range(families):
        fams[2 * family] = family
        fams[2 * family + 1] = family

    def citation(lines, level):
        lines.append(f"{level} SOUR @S{rng.randrange(sources)}@")
        lines.append(f"{level + 1} PAGE p. {rng.randint(1, 900)}")

    def event(lines, tag, year, note=False):
        lines.append(f"1 {tag}")
        lines.append(f"2 DATE {date(rng, year)}")
        lines.append(f"2 PLAC {rng.choice(place_names)}")
        citation(lines, 2)
        if note:
            lines.append(f"2 NOTE Synthetic note on a {tag} in {year}.")

    with open(out, "w", encoding="utf-8") as f:
        f.write("0 HEAD\n1 SOUR SYNTHETIC\n1 GEDC\n2 VERS 5.5.1\n2 FORM LINEAGE-LINKED\n1 CHAR UTF-8\n")
        for r in range(repos):
            f.write(f"0 @R{r}@ REPO\n1 NAME Archive {r}\n")
        for s in range(sources):
            f.write(f"0 @S{s}@ SOUR\n1 TITL Register {s}\n1 AUTH Clerk {s % 97}\n1 REPO @R{s % repos}@\n")
        for i in range(people):
            male = i % 2 == 0
            born = rng.randint(1700, 1950)
            lines = [f"0 @I{i}@ INDI"]
            given = rng.choice(GIVEN_M if male else GIVEN_F)
            lines.append(f"1 NAME {given} /{rng.choice(SURNAMES)}/")
            lines.append(f"1 SEX {'M' if male else 'F'}")
            event(lines, "BIRT", born, note=rng.random() < 0.5)
            if rng.random() < 0.6:
                event(lines, "DEAT", born + rng.randint(1, 95))
            for _ in range(rng.choice((1, 1, 2))):
                event(lines, "RESI", born + rng.randint(15, 60))
            if rng.random() < 0.5:
                lines.append(f"1 NOTE Synthetic biography of person {i}.")
            if i in famc:
                lines.append(f"1 FAMC @F{famc[i]}@")
            if i in fams:
                lines.append(f"1 FAMS @F{fams[i]}@")
            f.write("\n".join(lines) + "\n")
        for family in range(families):
            lines = [f"0 @F{family}@ FAM", f"1 HUSB @I{2 * family}@", f"1 WIFE @I{2 * family + 1}@"]
            event(lines, "MARR", rng.randint(1720, 1990), note=rng.random() < 0.3)
            for child in children.get(family, []):
                lines.append(f"1 CHIL @I{child}@")
            f.write("\n".join(lines) + "\n")
        f.write("0 TRLR\n")
    print(f"{out}: {people} people, {families} families, {places} places, {sources} sources, {repos} repositories")


if __name__ == "__main__":
    main()
