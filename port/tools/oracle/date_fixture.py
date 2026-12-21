#!/usr/bin/env python3
"""Write crates/saga-date/tests/data/date_oracle.jsonl from gramps/gen/lib/date.py.

Builds random dates with `Date.set` (every calendar, modifier, quality and new year, partial values, slash dates, invalid values) and records what Gramps computes for each: the result of `set` or its error, the fields, the string, the start and stop range, conversions, offsets. Then records, for random pairs, every `match` comparison and the `Span` between them. The seed is fixed, so the file only changes when this script or Gramps changes.

Preferences keep their Gramps defaults. A value Gramps fails to compute (a Python exception) is written as {"exception": name}.
"""

import json
import random
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import gramps_shim  # noqa: E402

ROOT = gramps_shim.ROOT
OUT = ROOT / "crates" / "saga-date" / "tests" / "data" / "date_oracle.jsonl"

date_module = gramps_shim.load_date()
Date = date_module.Date
Span = date_module.Span
DateError = sys.modules["gramps.gen.errors"].DateError

COMPARISONS = ["=", "==", "<", "<=", "<<", ">", ">=", ">>"]
NEWYEARS = [0, 0, 0, 0, 1, 2, 3, (3, 25), (9, 1), (4, 1)]


def guard(function):
    try:
        return function()
    except Exception as err:  # noqa: BLE001
        return {"exception": type(err).__name__}


def random_half(rng):
    year = rng.choice([0] + [rng.randint(1, 2100) for _ in range(12)] + [rng.randint(-200, -1)])
    month = rng.choice([0, 0] + list(range(1, 14)))
    day = rng.choice([0, 0] + list(range(1, 32)))
    slash = rng.random() < 0.05
    return [day, month, year, slash]


def random_spec(rng):
    modifier = rng.randrange(9)
    value = random_half(rng)
    if modifier in (4, 5) or rng.random() < 0.05:
        second = random_half(rng)
        if rng.random() < 0.7:
            # Mostly a stop after the start.
            second[2] = value[2] + rng.randint(0, 30) if value[2] else second[2]
        value += second
    return {
        "calendar": rng.choice([0, 0, 0, 1, 1, 2, 3, 4, 5, 6]),
        "modifier": modifier,
        "quality": rng.randrange(3),
        "value": value,
        "text": rng.choice(["", "", "", "Text comment", "about the war"]),
        "newyear": rng.choice(NEWYEARS),
    }


def make(spec):
    date = Date()
    newyear = spec["newyear"]
    date.set(
        spec["quality"],
        spec["modifier"],
        spec["calendar"],
        tuple(spec["value"]),
        spec["text"],
        tuple(newyear) if isinstance(newyear, list) else newyear,
    )
    return date


def fields(date):
    newyear = date.newyear
    return {
        "calendar": date.calendar,
        "modifier": date.modifier,
        "quality": date.quality,
        "dateval": list(date.dateval),
        "text": date.text,
        "sortval": date.sortval,
        "newyear": list(newyear) if isinstance(newyear, tuple) else newyear,
    }


def describe(date):
    record = {"fields": fields(date)}
    record["str"] = guard(lambda: str(date))
    record["range"] = guard(lambda: [list(x) for x in date.get_start_stop_range()])
    record["dow"] = guard(date.get_dow)
    record["high_year"] = guard(date.get_high_year)
    record["flags"] = guard(
        lambda: [
            date.is_empty(),
            date.is_regular(),
            date.is_valid(),
            date.get_valid(),
            date.is_full(),
            date.get_slash(),
        ]
    )
    record["ymd"] = guard(lambda: [list(date.get_ymd()), list(date.get_stop_ymd())])
    record["convert"] = guard(lambda: [fields(date.to_calendar(c)) for c in range(7)])
    record["offsets"] = guard(
        lambda: [fields(date.copy_offset_ymd(*o)) for o in [(1, 0, 0), (0, -13, 0), (0, 2, 40), (-3, 5, -61)]]
    )
    record["anniversary"] = guard(lambda: list(date.anniversary(1910)))

    def vague():
        copy = Date(date)
        copy.make_vague()
        return fields(copy)

    record["vague"] = guard(vague)
    # Serialization, as JSON (tuples become arrays).
    record["serialize"] = guard(lambda: json.loads(json.dumps(date.serialize())))
    record["serialize_no_text"] = guard(lambda: json.loads(json.dumps(date.serialize(no_text_date=True))))
    record["state"] = guard(lambda: json.loads(json.dumps(date.get_object_state())))
    return record


def span_record(d1, d2):
    def make_span():
        span = Span(d1, d2)
        return {
            "valid": span.valid,
            "negative": span.negative,
            "sort": list(span.sort),
            "minmax": list(span.minmax),
            "int": int(span),
            "tuple": guard(lambda: list(span.tuple())),
            "age": guard(span.as_age),
            "time": guard(span.as_time),
        }

    def formatted():
        out = []
        for precision in (1, 3):
            span = Span(d1, d2)
            out.append(span.format(precision=precision))
        return out

    return {"span": guard(make_span), "format": guard(formatted)}


def main():
    rng = random.Random(20261221)
    lines = [{"kind": "schema", "schema": Date.get_schema()}]
    made = []
    for _ in range(800):
        spec = random_spec(rng)
        try:
            date = make(spec)
        except DateError as err:
            lines.append({"kind": "set", "spec": spec, "error": err.value})
            continue
        made.append((spec, date))
        lines.append({"kind": "set", "spec": spec, **describe(date)})
    for _ in range(1000):
        (spec1, d1), (spec2, d2) = rng.choice(made), rng.choice(made)
        record = {"kind": "pair", "spec1": spec1, "spec2": spec2}
        record["match"] = [guard(lambda c=c: d1.match(d2, c)) for c in COMPARISONS]
        record["match_exact"] = guard(lambda: d1.match_exact(d2))
        record.update(span_record(d1, d2))
        lines.append(record)
    # Exact dates a few days to a lifetime apart, where Span._diff does most of its work.
    for _ in range(300):
        y1, m1, d1_ = rng.randint(1700, 2000), rng.randint(1, 12), rng.randint(1, 28)
        spec1 = {"calendar": 0, "modifier": 0, "quality": 0, "value": [d1_, m1, y1, False], "text": "", "newyear": 0}
        delta = rng.choice([rng.randint(0, 70), rng.randint(0, 800), rng.randint(0, 45000)])
        d2 = Date(*make(spec1).offset(delta))
        spec2 = {"calendar": 0, "modifier": 0, "quality": 0, "value": list(d2.dateval), "text": "", "newyear": 0}
        d1 = make(spec1)
        record = {"kind": "pair", "spec1": spec1, "spec2": spec2}
        record["match"] = [guard(lambda c=c: d1.match(d2, c)) for c in COMPARISONS]
        record["match_exact"] = guard(lambda: d1.match_exact(d2))
        record.update(span_record(d1, d2))
        lines.append(record)
    OUT.write_text("".join(json.dumps(line, separators=(",", ":")) + "\n" for line in lines), encoding="utf-8")
    errors = sum(1 for line in lines if "error" in line)
    print(f"{len(lines)} records ({errors} set errors) written to {OUT.relative_to(ROOT)}")


if __name__ == "__main__":
    main()
