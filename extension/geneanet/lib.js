// What needs neither the browser nor the site: tested by `just extension-test`.
const SagaSheet = typeof module === "undefined" ? globalThis.SagaSheet : require("./sheet.js");
const FamilySearch = typeof module === "undefined" ? globalThis.SagaFamilySearch : require("./familysearch.js");
const SagaGeneanet = (() => {
  // The version of the file, which Saga reads (crates/saga-calc/src/tool/geneanet.rs).
  const FORMAT = "saga-geneanet";
  const VERSION = 1;

  // An address of an image of Geneanet, in https; null for any other.
  const imageUrl = (text) => {
    if (!text) return null;
    let url;
    try {
      url = new URL(text, "https://gw.geneanet.org/");
    } catch {
      return null;
    }
    if (!["gw.geneanet.org", "www.geneanet.org"].includes(url.hostname)) return null;
    if (!["http:", "https:"].includes(url.protocol) || url.port) return null;
    url.protocol = "https:";
    return url.href;
  };

  // "1872-04-15", "/1872/4/15#" or "1892": year, month and day, 0 for what is not said; null when there is no year.
  const isoDate = (text) => {
    const found = /(\d{3,4})(?:[-/](\d{1,2})(?:[-/](\d{1,2}))?)?/.exec(text ?? "");
    if (!found) return null;
    const [, year, month = "0", day = "0"] = found;
    return `${year.padStart(4, "0")}-${month.padStart(2, "0")}-${day.padStart(2, "0")}`;
  };

  // "19050514" as Geneanet dates its documents.
  const documentDate = (text) => {
    const found = /^(\d{4})(\d{2})(\d{2})$/.exec(text ?? "");
    return found ? `${found[1]}-${found[2]}-${found[3]}` : null;
  };

  // A portrait cut out of a photo is a file of its own, which the media do not list: "…/<photo>/<portrait>.png".
  const cutPortrait = (url) => {
    const found = /\/(\d+)\/(\d+)\.(?:png|jpe?g)$/i.exec(url ? new URL(url).pathname : "");
    return found ? `${found[1]}-portrait-${found[2]}` : null;
  };

  // A person and their media, from what page.js read.
  const personOf = (page) => {
    if (page.site === "familysearch") return FamilySearch.personOf(page);
    const { media, tree } = page;
    const person = page.person.sheet ? { ...page.person, ...SagaSheet.read(page.person, new Date().getFullYear()) } : page.person;
    const portrait = imageUrl(person.portrait);
    const cut = cutPortrait(portrait);
    const name = [person.firstname, person.lastname].filter(Boolean).join(" ");
    return {
      key: `${tree}/${person.index}`,
      tree,
      index: person.index,
      // The tree of the person signed in, whom Geneanet calls its "wizard".
      own: page.mode === "w",
      contemporary: Boolean(person.contemporary),
      n: person.n,
      p: person.p,
      oc: person.oc,
      lastname: person.lastname,
      firstname: person.firstname,
      sex: person.sex ?? null,
      birth: isoDate(person.birth),
      death: isoDate(person.death),
      father: person.father ?? null,
      mother: person.mother ?? null,
      spouses: person.spouses ?? [],
      portrait,
      occupation: person.occupation ?? null,
      // A page "Fiche" gives the dates of birth and death alone.
      events: person.events ?? [[0, person.birth], [2, person.death]].filter(([, raw]) => raw).map(([type, raw]) => ({ type, name: "", raw: `/${isoDate(raw)?.replaceAll("-", "/")}#`, text: raw, place: null, source: null })),
      families: person.families ?? [],
      media: [
        ...(cut ? [{ key: cut, type: "portrait", title: name, date: null, url: portrait }] : []),
        ...media.flatMap((m) => {
          const url = imageUrl(m.doc_images?.original);
          return url
            ? [{ key: `${m.doc_id}-${m.doc_part_id}`, type: m.doc_type, title: m.doc_title ?? "", date: documentDate(m.doc_date), url }]
            : [];
        }),
      ],
    };
  };

  // Any tree the person can read, by their decision (port/notes.md, M9): someone whom Geneanet hides is not kept.
  const isShown = (page) => page.site === "familysearch" ? FamilySearch.isShown(page) : Boolean(page.person) && !page.person.hidden && !(page.person.n === "x" && page.person.p === "x");

  const EXTENSIONS = {
    "image/jpeg": "jpg",
    "image/png": "png",
    "image/gif": "gif",
    "image/webp": "webp",
    "image/tiff": "tif",
    "image/bmp": "bmp",
    "application/pdf": "pdf",
  };
  const extensionOf = (type) => EXTENSIONS[(type ?? "").split(";")[0].trim().toLowerCase()] ?? null;

  // What to make of an answer of the site: "ok", "missing" (this image only), or "refused" (ask nothing more).
  const verdict = (status, type) => {
    if (status === 404 || status === 410) return "missing";
    if ([401, 403, 429, 503].includes(status)) return "refused";
    if (status !== 200) return "failed";
    // A page in place of an image: a sign-in or a check that a human is there.
    return extensionOf(type) ? "ok" : "refused";
  };

  // The description of the recording, the first file of the archive. `family` is false when the user wants the person alone.
  const describe = (people, images, date, family = true) => {
    const byKey = new Map(images.map((image) => [image.key, image]));
    return {
      format: FORMAT,
      version: VERSION,
      recorded: date.toISOString(),
      ...(family ? {} : { family }),
      people: people.map(({ key, media, ...person }) => ({
        ...person,
        media: media.map(({ key: image, ...about }) => {
          const got = byKey.get(image);
          // Without the signature that opens an image for a day.
          const url = about.url.replace(/\?X-Amz-.*$/, "");
          return { id: image, ...about, url, file: got?.state === "done" ? fileOf(got) : null };
        }),
      })),
    };
  };

  const fileOf = (image) => `images/${image.key}.${extensionOf(image.type)}`;

  // The 512 bytes in front of a file in a tar archive (POSIX ustar).
  const tarHeader = (name, size, seconds) => {
    const bytes = new Uint8Array(512);
    const put = (text, at) => bytes.set(new TextEncoder().encode(text), at);
    const octal = (value, length) => value.toString(8).padStart(length - 1, "0");
    if (new TextEncoder().encode(name).length > 100) throw new RangeError(`name too long: ${name}`);
    put(name, 0);
    put(octal(0o644, 8), 100);
    put(octal(0, 8), 108);
    put(octal(0, 8), 116);
    put(octal(size, 12), 124);
    put(octal(seconds, 12), 136);
    put("        ", 148);
    put("0", 156);
    put("ustar", 257);
    put("00", 263);
    const sum = bytes.reduce((total, byte) => total + byte, 0);
    put(`${octal(sum, 7)}\0 `, 148);
    return bytes;
  };

  // A tar archive of these files ({ name, blob }).
  const tar = (files, date) => {
    const seconds = Math.floor(date.getTime() / 1000);
    const parts = files.flatMap(({ name, blob }) => [
      tarHeader(name, blob.size, seconds),
      blob,
      new Uint8Array((512 - (blob.size % 512)) % 512),
    ]);
    return new Blob([...parts, new Uint8Array(1024)], { type: "application/x-tar" });
  };

  const archive = (people, images, date, family) => {
    const about = new Blob([JSON.stringify(describe(people, images, date, family), null, 1)]);
    const got = images.filter((image) => image.state === "done");
    return tar([{ name: "geneanet.json", blob: about }, ...got.map((image) => ({ name: fileOf(image), blob: image.blob }))], date);
  };

  return { imageUrl, isoDate, documentDate, personOf, isShown, extensionOf, verdict, describe, archive };
})();

if (typeof module !== "undefined") module.exports = SagaGeneanet;
