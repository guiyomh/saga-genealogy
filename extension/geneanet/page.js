// Runs in the page itself, where Geneanet keeps the person shown and their media: reads them when content.js asks, and asks nothing of the site.
(() => {
  const parse = (text) => {
    try {
      return JSON.parse(text);
    } catch {
      return null;
    }
  };

  // The person of the side panel, in the tree: birth, death, parents and spouses, as the page received them.
  const inTree = (panel) => {
    const person = window.angular?.element(panel).isolateScope()?.ctrl?.person;
    if (!person) return null;
    const short = (p) => (p ? { n: p.n, p: p.p } : null);
    const event = (type) => (person.events?.elements ?? []).find((e) => e.type === type)?.date_raw ?? null;
    return {
      index: person.index,
      birth: event(0),
      death: event(2),
      father: short(person.father),
      mother: short(person.mother),
      spouses: (person.families ?? []).map((f) => short(f.spouse)).filter(Boolean),
      portrait: person.image ?? null,
    };
  };

  // The person of a page "Fiche": its description for search engines.
  const inSheet = () => {
    for (const script of document.querySelectorAll('script[type="application/ld+json"]')) {
      const data = parse(script.textContent);
      if (data?.["@type"] === "Person") {
        return { birth: data.birthDate ?? null, death: data.deathDate ?? null, portrait: data.image ?? null };
      }
    }
    return {};
  };

  const read = () => {
    const get = (key) => {
      try {
        return window.GeneanetKeys?.get(`gntGeneweb.${key}`) ?? null;
      } catch {
        return null;
      }
    };
    const person = get("person");
    if (!person?.n && !person?.p) return { mode: get("mode") };
    const panel = document.querySelector("gw-graph-tree-fiche");
    const about = panel ? inTree(panel) : inSheet();
    // After a click in the tree, the panel comes a moment after the media.
    if (panel && about?.index !== person.index) return { mode: get("mode"), loading: true };
    return {
      mode: get("mode"),
      tree: get("basename"),
      person: {
        index: person.index,
        n: person.n,
        p: person.p,
        oc: person.oc ?? 0,
        lastname: person.lastname,
        firstname: person.firstname,
        sex: person.sex,
        ...about,
      },
      media: get("media") ?? [],
    };
  };

  document.addEventListener("saga-geneanet-ask", () => {
    let answer = {};
    try {
      answer = read();
    } catch (error) {
      answer = { error: String(error) };
    }
    document.dispatchEvent(new CustomEvent("saga-geneanet-answer", { detail: JSON.stringify(answer) }));
  });
})();
