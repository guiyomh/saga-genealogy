// Reads what a page "Fiche" of Geneanet writes in French or in English, which page.js copies: dates, places, parents, unions and children. In another language, the dates of its description for search engines are what is left. Tested by `just extension-test`.
globalThis.SagaSheet = (() => {
  const fold = (text) => text.normalize("NFD").replace(/[\u0300-\u036f]/g, "").toLowerCase().replace(/[^a-z0-9]+/g, " ").trim();

  const MONTHS = [
    ["janvier", "fevrier", "mars", "avril", "mai", "juin", "juillet", "aout", "septembre", "octobre", "novembre", "decembre"],
    ["january", "february", "march", "april", "may", "june", "july", "august", "september", "october", "november", "december"],
  ];
  const monthOf = (word) => Math.max(...MONTHS.map((names) => names.indexOf(word))) + 1;

  // How GeneWeb marks a date that is not exact.
  const PRECISIONS = [
    [/^(apres|after)\b/, ">"],
    [/^(avant|before)\b/, "<"],
    [/^(vers|about|circa|ca)\b/, "~"],
    [/^(peut etre|possibly|maybe|perhaps)\b/, "?"],
  ];

  const nothing = { raw: null, text: null, place: null, source: null };

  // "le 27 septembre 1797 (mercredi)", "après 1845", "in May 1812": the date as GeneWeb keeps it; null when it is none.
  const dateOf = (text) => {
    let words = fold(text.replace(/\([^)]*\)/g, " "));
    if (!/\d/.test(words)) return null;
    let mark = "";
    for (const [start, precision] of PRECISIONS) {
      if (start.test(words)) {
        mark = precision;
        words = words.replace(start, "").trim();
      }
    }
    const found = /^(?:(?:le|en|on|in|the) )?(?:(\d{1,2})(?:er|st|nd|rd|th)? )?(?:([a-z]+) )?(\d{3,4})$/.exec(words);
    const month = found?.[2] ? monthOf(found[2]) : 0;
    if (!found || (found[2] && month === 0) || (found[1] && !found[2])) return { raw: text.trim(), text: text.trim() };
    return { raw: `${mark}/${found[3]}/${month}/${Number(found[1] ?? 0)}#`, text: text.trim() };
  };

  // The years beside a relative: "1759-1845", "1788-", "1763-1829..1845", "/1788-1845/".
  const yearOf = (text) => {
    const year = text.trim();
    if (!/\d/.test(year)) return { ...nothing };
    const found = /^([/~<>]|ca )?(\d{3,4})(\/)?$/.exec(year);
    if (!found) return { ...nothing, raw: year, text: year };
    const mark = found[3] ? ">" : { "/": "<", "<": "<", ">": ">", "~": "~", "ca ": "~" }[found[1]] ?? "";
    return { ...nothing, raw: `${mark}/${found[2]}/0/0#`, text: year };
  };

  // "Marie-Anne LE GÉANT" in two: the surname is what the address gives, and a title or a nickname may follow it.
  const nameOf = (name, n) => {
    const words = name.split(" ");
    for (let end = words.length; end > 0; end--) {
      for (let at = 0; at < end; at++) {
        const lastname = words.slice(at, end).join(" ");
        if (fold(lastname) === fold(n)) return { firstname: words.slice(0, at).join(" "), lastname };
      }
    }
    return { firstname: words.slice(0, -1).join(" "), lastname: words.at(-1) };
  };

  const yearIn = (told) => Number(/\d{3,4}/.exec(told?.raw ?? "")?.[0] ?? 0);
  // Perhaps alive: nobody says they are dead, and they were born less than a hundred years ago, or when is not said.
  const isRecent = (birth, death, around, thisYear) => !death?.raw && (yearIn(birth) || around) > thisYear - 100;

  const LINES = [
    [/^(née?|born)(?=\s|$)/iu, 0, "naissance"],
    [/^bapti[sz]/iu, 1, "baptême"],
    [/^(d[ée]c[ée]d|mort|died|deceased|dead)/iu, 2, "décès"],
    [/^(inhum|buried)/iu, 3, "inhumation"],
    [/^(incin|cremated)/iu, 4, "crémation"],
  ];
  const SOURCES = [/^(naissance|birth)/i, /^(bapt|christ)/i, /^(d[ée]c[èe]s|death)/i, /^(inhum|burial)/i, /^(inci|cr[ée]mation)/i];
  const AGE = /,?\s*(à l['’]âge de|âgée? de|at the age of|age at death|aged).*$/iu;

  const eventOf = (line) => {
    const kind = LINES.find(([start]) => start.test(line));
    if (!kind) return null;
    const rest = line.replace(/^\S+\s*/u, "").replace(AGE, "");
    const at = rest.search(/\s-\s/);
    const when = at < 0 ? rest : rest.slice(0, at);
    const place = at < 0 ? (rest.startsWith("- ") ? rest.slice(2) : null) : rest.slice(at + 3);
    const date = dateOf(when.trim());
    return { type: kind[1], name: kind[2], raw: null, text: null, ...date, place: place?.trim() || null, source: null };
  };

  // "le 14 janvier 1826 (samedi), Rezé, 44400, France," in two; a place may come without a date.
  const wedding = (text) => {
    const parts = text.split(",").map((part) => part.trim()).filter(Boolean);
    const date = parts.length > 0 && !/^\d{4,5}$/.test(parts[0]) ? dateOf(parts[0]) : null;
    return { ...nothing, ...date, place: (date ? parts.slice(1) : parts).join(", ") || null };
  };

  // What personOf of lib.js expects of the tree's panel, from the lists of the page.
  const read = ({ sheet, n, firstname, lastname, sex, birth, death, birthPlace }, thisYear) => {
    const events = sheet.lines.map(eventOf).filter(Boolean);
    const has = (type) => events.some((event) => event.type === type);
    const iso = (type, name, date, place) => {
      const [year, month = 0, day = 0] = (date ?? "").split("-").map(Number);
      if (year && !has(type)) events.push({ type, name, raw: `/${year}/${month}/${day}#`, text: date, place, source: null });
    };
    iso(0, "naissance", birth, birthPlace ?? null);
    iso(2, "décès", death, null);
    const born = yearIn(events.find((event) => event.type === 0));
    const relative = (told) => {
      if (!told || (told.n === "x" && told.p === "x")) return null;
      const [from = "", to = ""] = told.years.split("-");
      const dates = { birth: yearOf(from), death: yearOf(to) };
      return { n: told.n, p: told.p, oc: told.oc, sex: told.sex, ...nameOf(told.name, told.n), ...dates, contemporary: isRecent(dates.birth, dates.death, born, thisYear) };
    };
    const told = (matches) => {
      const line = sheet.sources.find((source) => matches.test(source));
      return line ? line.slice(line.indexOf(":") + 1).trim() : null;
    };
    for (const event of events) event.source = told(SOURCES[event.type]);
    const families = sheet.unions.map((union) => {
      const married = /^mari|^married/i.test(union.lead);
      const marriage = wedding(union.when);
      // The source of one of several unions does not say which.
      if (sheet.unions.length === 1) marriage.source = told(/^(union|mariage|marriage)/i);
      return { spouse: relative(union.spouse), children: union.children.map(relative).filter(Boolean), married, marriage, divorced: union.divorced, divorce: { ...nothing } };
    });
    // The lines that are no event: the occupation, when the page is in a language read here.
    const others = sheet.lines.filter((line) => !eventOf(line) && !/\d/.test(line));
    const [father, mother] = sheet.parents.length === 1 && sheet.parents[0]?.sex === "female" ? [null, sheet.parents[0]] : sheet.parents;
    const dead = events.some((event) => event.type >= 2);
    return {
      ...(firstname || lastname ? { firstname, lastname } : nameOf(sheet.title, n)),
      sex: sex ?? sheet.sex,
      father: relative(father),
      mother: relative(mother),
      spouses: families.map((family) => family.spouse).filter(Boolean),
      events,
      families,
      occupation: (sheet.lines.some(eventOf) && others[0]) || null,
      contemporary: !dead && born > thisYear - 100,
    };
  };

  return { read, dateOf, yearOf, nameOf };
})();

if (typeof module !== "undefined") module.exports = globalThis.SagaSheet;
