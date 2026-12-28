// A person of FamilySearch's Family Tree, from the answers that familysearch-page.js kept, in the form of lib.js. Tested by `just extension-test`.
globalThis.SagaFamilySearch = (() => {
  const TREE = "FamilySearch";
  // Where the site keeps the portraits: the manifests name it too.
  const PORTRAITS = "https://ps-services-us-east-1-914248642252-tps.s3.amazonaws.com";
  const nothing = { raw: null, text: null, place: null, source: null };

  // As the site shows it; a marriage comes without the text in the user's language.
  const wordsOf = (told) => told?.localizedText || told?.normalizedText || told?.originalText || null;

  // GEDCOM X, "+1811-02-01", "A+1786" (about), "/+1850" (before), "+1845/" (after): the date as GeneWeb writes it, which Saga reads. The rest, such as "+1730/+1735", stays in words.
  const dateOf = (date) => {
    const text = wordsOf(date);
    const found = /^(A|\/)?\+(\d{4})(?:-(\d{2}))?(?:-(\d{2}))?(?:T[^/]*)?(\/)?$/.exec(date?.formalText ?? "");
    if (!found || (found[1] && found[5])) return { raw: text, text };
    const mark = found[5] ? ">" : { A: "~", "/": "<" }[found[1]] ?? "";
    return { raw: `${mark}/${Number(found[2])}/${Number(found[3] ?? 0)}/${Number(found[4] ?? 0)}#`, text };
  };

  const eventOf = (conclusion) => {
    const { date, place } = conclusion?.details ?? {};
    return { ...nothing, ...dateOf(date), place: wordsOf(place) };
  };

  // "1811–1850", "1786–Décédée", "Décédé".
  const years = (lifespan) => {
    const parts = (lifespan ?? "").split("–");
    const year = (part) => (/^\s*\d{3,4}\s*$/.test(part ?? "") ? { ...nothing, raw: `/${Number(part)}/0/0#`, text: part.trim() } : { ...nothing });
    return { birth: year(parts[0]), death: year(parts[1]) };
  };

  // Who they are: their identifier takes the place of the address of a page of Geneanet.
  const about = (person) => {
    const [form] = person.nameConclusion?.details?.nameForms ?? [];
    return {
      n: person.id,
      p: "",
      oc: 0,
      firstname: form?.givenPart || (form?.familyPart ? "" : person.name),
      lastname: form?.familyPart || "",
      sex: { MALE: "male", FEMALE: "female" }[person.gender] ?? null,
      contemporary: Boolean(person.living),
    };
  };
  // The site may keep a place for a relative whom nobody has named: that says nothing.
  const relative = (person) => {
    if (!person?.id) return null;
    const known = about(person);
    return known.firstname?.trim() || known.lastname.trim() ? { ...known, ...years(person.lifespan) } : null;
  };

  // The portrait whole; the page itself shows it small. The address serves for a day.
  const portraitOf = (portrait, title) => {
    const id = /\d+$/.exec(portrait?.id ?? "")?.[0];
    const url = URL.parse(portrait?.portraitUrls?.originalUrl ?? "");
    return id && url?.origin === PORTRAITS ? [{ key: `familysearch-${id}`, type: "media_portrait", title, date: null, url: url.href }] : [];
  };

  const isShown = ({ card }) => Boolean(card?.id && card.name);

  const personOf = ({ id, card, family, portrait }) => {
    const parents = (family?.parents ?? []).find((couple) => couple.preferred) ?? family?.parents?.[0];
    const both = [parents?.parent1, parents?.parent2].filter((parent) => parent?.id);
    const father = both.find((parent) => parent.gender === "MALE") ?? null;
    const families = (family?.spouses ?? [])
      .map((couple) => ({
        spouse: relative([couple.parent1, couple.parent2].find((one) => one?.id && one.id !== id)),
        children: (couple.children ?? []).map(({ child }) => relative(child)).filter(Boolean),
        married: couple.event?.type === "MARRIAGE",
        marriage: couple.event?.type === "MARRIAGE" ? eventOf(couple.event) : { ...nothing },
        divorced: false,
        divorce: { ...nothing },
      }))
      .filter(({ spouse, children }) => spouse || children.length > 0);
    const events = [[0, "birth", card.birth], [2, "death", card.death]].map(([type, name, conclusion]) => ({ type, name, ...eventOf(conclusion) }));
    return {
      ...about(card),
      key: `${TREE}/${id}`,
      tree: TREE,
      index: null,
      own: false,
      birth: null,
      death: null,
      father: relative(father),
      mother: relative(both.find((parent) => parent !== father)),
      spouses: families.map(({ spouse }) => spouse).filter(Boolean),
      portrait: null,
      occupation: null,
      events: events.filter(({ raw, place }) => raw || place),
      families,
      media: portraitOf(portrait, card.name),
    };
  };

  return { isShown, personOf, dateOf };
})();

if (typeof module !== "undefined") module.exports = globalThis.SagaFamilySearch;
