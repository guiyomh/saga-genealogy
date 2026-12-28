// Runs in the page itself, where Geneanet keeps the person shown and their media: reads them when content.js asks, and asks nothing of the site.
(() => {
  const parse = (text) => {
    try {
      return JSON.parse(text);
    } catch {
      return null;
    }
  };

  // Geneanet may put links in a source or a place: their text alone.
  const plain = (text) => {
    if (!text) return null;
    return text.includes("<") ? new DOMParser().parseFromString(text, "text/html").body.textContent : text;
  };

  // A parent, a spouse or a child, with what the panel says of them; null for one whose name Geneanet hides.
  const relative = (p) =>
    p && !p.name_is_hidden
      ? {
          index: p.index,
          n: p.n,
          p: p.p,
          oc: p.oc ?? null,
          lastname: p.lastname,
          firstname: p.firstname,
          sex: ["male", "female"][p.sex] ?? null,
          contemporary: Boolean(p.is_contemporary),
          birth: { raw: p.birth_date_raw ?? null, text: plain(p.birth_short_date), place: plain(p.birth_place) },
          death: { raw: p.death_date_raw ?? null, text: plain(p.death_short_date), place: plain(p.death_place) },
        }
      : null;

  // The person of the side panel, in the tree: their events, parents, spouses and children, as the page received them.
  const inTree = (panel) => {
    const person = window.angular?.element(panel).isolateScope()?.ctrl?.person;
    if (!person) return null;
    const events = person.events?.elements ?? [];
    const raw = (type) => events.find((e) => e.type === type)?.date_raw ?? null;
    return {
      index: person.index,
      hidden: Boolean(person.name_is_hidden),
      contemporary: Boolean(person.is_contemporary),
      birth: raw(0),
      death: raw(2),
      father: relative(person.father),
      mother: relative(person.mother),
      spouses: (person.families ?? []).map((f) => relative(f.spouse)).filter(Boolean),
      portrait: person.image ?? null,
      occupation: plain(person.occupation),
      events: events.map((e) => ({ type: e.type, name: e.name ?? "", raw: e.date_raw ?? null, text: plain(e.date_long ?? e.date), place: plain(e.place), source: plain(e.src) })),
      families: (person.families ?? []).map((f) => ({
        spouse: relative(f.spouse),
        children: (f.children ?? []).map(relative).filter(Boolean),
        married: f.marriage_type === 0,
        marriage: { raw: f.marriage_date_raw ?? null, text: plain(f.marriage_date_long), place: plain(f.marriage_place), source: plain(f.marriage_src) },
        divorced: f.divorce_type === 1,
        divorce: { raw: f.divorce_date_raw ?? null, text: plain(f.divorce_date_long), place: null, source: null },
      })),
    };
  };

  const words = (node) => node?.textContent.replace(/\s+/g, " ").trim() ?? "";
  const matching = (nodes, selector) => [...(nodes ?? [])].filter((node) => node.matches(selector));

  const sexOf = (pictures) => pictures.map((img) => /\/((fe)?male)\.png/.exec(img.src)?.[1]).find(Boolean) ?? null;

  // A person named on a page "Fiche": the link to their page, their years, and the picture that says their sex.
  const named = (item) => {
    const link = matching(item.children, "a[href]").find((a) => new URL(a.href).searchParams.has("n"));
    if (!link) return null;
    const { searchParams } = new URL(link.href);
    return {
      name: words(link),
      n: searchParams.get("n"),
      p: searchParams.get("p") ?? "",
      oc: Number(searchParams.get("oc") ?? 0),
      years: words(matching(item.children, "bdo")[0]),
      sex: sexOf(matching(item.children, "img")),
    };
  };

  // The lists of a page "Fiche", as they are written; sheet.js reads them.
  const lists = (title) => {
    const sheet = title.closest("#perso") ?? document;
    // Geneanet marks the parts of the page in comments, the same in every language.
    const part = (mark) => {
      const walker = document.createTreeWalker(sheet, NodeFilter.SHOW_COMMENT);
      while (walker.nextNode()) {
        if (!walker.currentNode.data.trim().startsWith(mark)) continue;
        for (let node = walker.currentNode.nextSibling; node && node.nodeType !== Node.COMMENT_NODE; node = node.nextSibling) {
          if (node.nodeName === "UL") return matching(node.children, "li");
        }
      }
      return [];
    };
    const first = [...sheet.querySelectorAll("ul")].find((ul) => title.compareDocumentPosition(ul) & Node.DOCUMENT_POSITION_FOLLOWING);
    return {
      title: words(title),
      sex: sexOf([...title.querySelectorAll("img")]),
      lines: first && !first.querySelector("bdo") ? matching(first.children, "li").map(words) : [],
      parents: part("Parents").map(named),
      unions: part("Union").map((item) => ({
        lead: words(item.firstChild?.nodeType === Node.TEXT_NODE ? item.firstChild : null) || words(item).slice(0, 20),
        when: words(matching(item.children, "em")[0]),
        divorced: /divorc/i.test([...item.childNodes].filter((n) => n.nodeName !== "UL").map(words).join(" ")),
        spouse: named(item),
        children: matching(item.children, "ul").flatMap((ul) => matching(ul.children, "li")).map(named),
      })),
      sources: [...sheet.querySelectorAll("ul.fiche-source-ind > li")].map(words),
    };
  };

  // The person of a page "Fiche": its description for search engines, and what it writes.
  const inSheet = () => {
    const title = document.querySelector("h1.name");
    const sheet = title ? { sheet: lists(title) } : {};
    for (const script of document.querySelectorAll('script[type="application/ld+json"]')) {
      const data = parse(script.textContent);
      if (data?.["@type"] === "Person") {
        return { birth: data.birthDate ?? null, death: data.deathDate ?? null, birthPlace: data.birthPlace?.address ?? null, portrait: data.image ?? null, ...sheet };
      }
    }
    return sheet;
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
        sex: ["male", "female"][person.sex] ?? person.sex,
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
