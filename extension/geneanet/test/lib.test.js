// Run by `just extension-test`. The family is invented.
const test = require("node:test");
const assert = require("node:assert");
const { execFileSync } = require("node:child_process");
const { mkdtempSync, writeFileSync, readFileSync } = require("node:fs");
const { join } = require("node:path");
const { tmpdir } = require("node:os");
const { runInNewContext } = require("node:vm");
const lib = require("../lib.js");

const page = {
  mode: "w",
  tree: "exemple",
  person: { index: 7, n: "durand", p: "jean marie", oc: 0, lastname: "DURAND", firstname: "Jean Marie", sex: "male", birth: "/1872/4/5#", death: "1939-08-31" },
  media: [
    { doc_id: 10, doc_part_id: 0, doc_type: "acte", doc_title: "Acte de naissance", doc_date: "18720405", doc_images: { original: "//www.geneanet.org/public/img/actes/pictures/aa/bb/100/100.jpg" } },
    { doc_id: 11, doc_part_id: 200, doc_type: "media_portrait", doc_title: "Jean", doc_date: null, doc_images: { original: "//gw.geneanet.org/public/img/media/deposits/aa/bb/200/normal.jpg?t=1" } },
    { doc_id: 12, doc_part_id: 0, doc_type: "acte", doc_title: "Elsewhere", doc_date: null, doc_images: { original: "https://example.org/a.jpg" } },
  ],
};

test("a person and their media", () => {
  const person = lib.personOf(page);
  assert.equal(person.key, "exemple/7");
  assert.equal(person.birth, "1872-04-05");
  assert.equal(person.death, "1939-08-31");
  assert.deepEqual(person.media, [
    { key: "10-0", type: "acte", title: "Acte de naissance", date: "1872-04-05", url: "https://www.geneanet.org/public/img/actes/pictures/aa/bb/100/100.jpg" },
    { key: "11-200", type: "media_portrait", title: "Jean", date: null, url: "https://gw.geneanet.org/public/img/media/deposits/aa/bb/200/normal.jpg?t=1" },
  ]);
});

test("a portrait cut out of a photo is one more image", () => {
  const cut = "http://gw.geneanet.org/public/img/media/deposits/aa/bb/300/4567.png";
  const person = lib.personOf({ ...page, person: { ...page.person, portrait: cut } });
  assert.equal(person.media.length, 3);
  assert.deepEqual(person.media[0], { key: "300-portrait-4567", type: "portrait", title: "Jean Marie DURAND", date: null, url: cut.replace("http:", "https:") });
  const whole = "http://gw.geneanet.org/public/img/media/deposits/aa/bb/200/medium.jpg?t=1";
  assert.equal(lib.personOf({ ...page, person: { ...page.person, portrait: whole } }).media.length, 2);
});

test("any tree that shows the person", () => {
  assert.ok(lib.isShown(page));
  assert.ok(lib.isShown({ ...page, mode: "" }));
  assert.equal(lib.personOf(page).own, true);
  assert.equal(lib.personOf({ ...page, mode: "" }).own, false);
  assert.ok(!lib.isShown({ ...page, person: { ...page.person, hidden: true } }));
  assert.ok(!lib.isShown({ mode: "w" }));
});

test("a page without the tree's panel gives the birth and the death", () => {
  const events = lib.personOf(page).events;
  assert.deepEqual(events.map((e) => [e.type, e.raw]), [[0, "/1872/04/05#"], [2, "/1939/08/31#"]]);
});

// page.js in a page that holds what Geneanet's tree does: the shape of its data was read on the site on 2026-12-28, the family is invented.
const readPage = (panelPerson, mode = "") => {
  const listeners = {};
  let answer = null;
  const keys = { mode, basename: "exemple", media: [], person: { index: panelPerson.index, n: "moreau", p: "louis", oc: 0, lastname: "MOREAU", firstname: "Louis", sex: "male" } };
  const context = {
    window: {
      GeneanetKeys: { get: (key) => keys[key.replace("gntGeneweb.", "")] },
      angular: { element: () => ({ isolateScope: () => ({ ctrl: { person: panelPerson } }) }) },
    },
    document: { querySelector: () => ({}), addEventListener: (name, act) => (listeners[name] = act), dispatchEvent: (event) => (answer = JSON.parse(event.detail)) },
    CustomEvent: class { constructor(name, { detail }) { this.detail = detail; } },
  };
  runInNewContext(readFileSync(join(__dirname, "../page.js"), "utf8"), context);
  listeners["saga-geneanet-ask"]();
  return answer;
};

test("what the tree's panel says of a person", () => {
  const simple = (index, firstname, sex, more) => ({ index, sex, lastname: "MOREAU", firstname, n: "moreau", p: firstname.toLowerCase(), birth_date_raw: "/1759/2/14#", birth_short_date: "1759", birth_place: "Vertou", death_date_raw: null, death_short_date: null, death_place: null, is_contemporary: false, name_is_hidden: false, ...more });
  const panel = {
    index: 9, name_is_hidden: false, is_contemporary: false, occupation: "Cultivateur", image: null,
    father: simple(10, "Paul", 0), mother: simple(11, "x", 1, { name_is_hidden: true }),
    events: { elements: [{ type: 0, name: "naissance", date: "27 sept. 1797", date_long: "27 septembre 1797", date_raw: "/1797/9/27#", place: "Vertou", src: "acte 27" }] },
    families: [{ spouse: simple(12, "Anne", 1), children: [simple(13, "Jean", 0)], marriage_type: 0, marriage_date_raw: "/1826/1/14#", marriage_date_long: "14 janvier 1826", marriage_place: "Rezé", marriage_src: null, divorce_type: 0, divorce_date_raw: null }],
  };
  const page = readPage(panel);
  assert.ok(lib.isShown(page));
  const person = lib.personOf(page);
  assert.equal(person.own, false);
  assert.deepEqual(person.events, [{ type: 0, name: "naissance", raw: "/1797/9/27#", text: "27 septembre 1797", place: "Vertou", source: "acte 27" }]);
  assert.equal(person.father.sex, "male");
  assert.equal(person.father.birth.raw, "/1759/2/14#");
  // Geneanet hides her name.
  assert.equal(person.mother, null);
  assert.deepEqual([person.families[0].spouse.sex, person.families[0].children[0].firstname, person.families[0].married, person.families[0].marriage.place], ["female", "Jean", true, "Rezé"]);
  assert.ok(!lib.isShown(readPage({ ...panel, name_is_hidden: true }, "w")));
});

test("dates", () => {
  assert.equal(lib.isoDate("/1892/0/0#"), "1892-00-00");
  assert.equal(lib.isoDate("1892"), "1892-00-00");
  assert.equal(lib.isoDate("</2008/9/1#"), "2008-09-01");
  assert.equal(lib.isoDate(null), null);
  assert.equal(lib.documentDate("1905"), null);
});

test("answers of the site", () => {
  assert.equal(lib.verdict(200, "image/jpeg"), "ok");
  assert.equal(lib.verdict(200, "text/html; charset=utf-8"), "refused");
  assert.equal(lib.verdict(403, "text/html"), "refused");
  assert.equal(lib.verdict(429, ""), "refused");
  assert.equal(lib.verdict(404, "text/html"), "missing");
  assert.equal(lib.verdict(500, ""), "failed");
});

test("the archive is one tar reads", async () => {
  const image = { key: "11-200", state: "done", type: "image/png", blob: new Blob([new Uint8Array(1000).fill(7)]) };
  const lost = { key: "10-0", state: "failed" };
  const file = lib.archive([lib.personOf(page)], [image, lost], new Date("2026-12-25T10:00:00Z"));
  const dir = mkdtempSync(join(tmpdir(), "saga-"));
  writeFileSync(join(dir, "a.tar"), new Uint8Array(await file.arrayBuffer()));
  execFileSync("tar", ["-xf", "a.tar"], { cwd: dir });
  assert.equal(readFileSync(join(dir, "images/11-200.png")).length, 1000);
  const about = JSON.parse(readFileSync(join(dir, "geneanet.json"), "utf8"));
  assert.equal(about.format, "saga-geneanet");
  assert.deepEqual(about.people[0].media.map((m) => m.file), [null, "images/11-200.png"]);
  assert.equal(about.people[0].key, undefined);
});

test("the two languages say the same things", () => {
  const read = (l) => JSON.parse(readFileSync(join(__dirname, `../_locales/${l}/messages.json`), "utf8"));
  assert.deepEqual(Object.keys(read("en")), Object.keys(read("fr")));
});

test("Chrome's extension is the one of Firefox", () => {
  const manifest = (path) => JSON.parse(readFileSync(join(__dirname, path)));
  const firefox = manifest("../manifest.json");
  const chrome = manifest("../chrome/manifest.json");
  for (const key of ["name", "description", "version", "default_locale", "icons", "content_scripts"]) assert.deepEqual(chrome[key], firefox[key], key);
  assert.deepEqual(chrome.action, firefox.browser_action);
  assert.deepEqual(chrome.host_permissions, firefox.permissions.filter((p) => /^https?:/.test(p)));
});

test("what a page Fiche writes", () => {
  const sheet = require("../sheet.js");
  assert.equal(sheet.dateOf("le 27 septembre 1797 (mercredi)").raw, "/1797/9/27#");
  assert.equal(sheet.dateOf("le 1er août 1801").raw, "/1801/8/1#");
  assert.equal(sheet.dateOf("après 1845").raw, ">/1845/0/0#");
  assert.equal(sheet.dateOf("vers février 1820").raw, "~/1820/2/0#");
  assert.equal(sheet.dateOf("before 12 May 1820").raw, "</1820/5/12#");
  // In words, as it is.
  assert.equal(sheet.dateOf("entre 1730 et 1735").raw, "entre 1730 et 1735");
  assert.equal(sheet.dateOf("12 brumaire 1802").raw, "12 brumaire 1802");
  assert.equal(sheet.dateOf("Vertou"), null);
  assert.deepEqual(["1759", "1845/", "/1788", "1730..1735", ""].map((year) => sheet.yearOf(year).raw), ["/1759/0/0#", ">/1845/0/0#", "</1788/0/0#", "1730..1735", null]);
  assert.deepEqual(sheet.nameOf("Marie-Anne LE GÉANT", "le geant"), { firstname: "Marie-Anne", lastname: "LE GÉANT" });
});

test("the person of a page Fiche", () => {
  const told = (name, n, p, years, sex) => ({ name, n, p, oc: 0, years, sex });
  const sheet = {
    title: "Louis MOREAU (dit le Grand)",
    sex: "male",
    lines: ["Né le 27 septembre 1797 (mercredi) - Vertou, 44120, Loire-Atlantique", "Décédé après 1845 - Rezé, à l’âge de 48 ans environ", "Cultivateur"],
    parents: [told("Paul MOREAU", "moreau", "paul", "1759-1845", "male"), told("Jeanne ÉMERY", "emery", "jeanne", "1763-1829..1845", "female")],
    unions: [{ lead: "Marié", when: "le 14 janvier 1826 (samedi), Rezé, 44400, Loire-Atlantique,", divorced: false, spouse: told("Anne LAIR", "lair", "anne", "1788-", "female"), children: [told("Jean MOREAU", "moreau", "jean", "1828-1899", "male"), told("x x", "x", "x", "", null)] }],
    sources: ["Naissance: acte 27", "Union: acte 3"],
  };
  const about = { index: 3, n: "moreau", p: "louis", oc: 2, birth: "1797-09-27", death: "1845", portrait: null, sheet };
  const person = lib.personOf({ mode: "", tree: "exemple", media: [], person: about });
  assert.deepEqual(person.events.map((e) => [e.type, e.raw, e.place, e.source]), [
    [0, "/1797/9/27#", "Vertou, 44120, Loire-Atlantique", "acte 27"],
    [2, ">/1845/0/0#", "Rezé", null],
  ]);
  assert.deepEqual([person.firstname, person.lastname, person.sex], ["Louis", "MOREAU", "male"]);
  assert.equal(person.occupation, "Cultivateur");
  assert.deepEqual([person.father.firstname, person.mother.lastname, person.mother.contemporary], ["Paul", "ÉMERY", false]);
  const [family] = person.families;
  assert.deepEqual([family.married, family.marriage.raw, family.marriage.place, family.marriage.source], [true, "/1826/1/14#", "Rezé, 44400, Loire-Atlantique", "acte 3"]);
  // Nobody whose name Geneanet hides.
  assert.deepEqual(family.children.map((c) => c.firstname), ["Jean"]);
  assert.equal(person.contemporary, false);
  assert.equal(person.sheet, undefined);

  // In a language that is not read, the dates of the description are left.
  const other = lib.personOf({ mode: "", tree: "exemple", media: [], person: { ...about, sheet: { title: "Louis MOREAU", sex: "male", lines: ["Geboren am 27. September 1797"], parents: [], unions: [], sources: [] } } });
  assert.deepEqual(other.events.map((e) => [e.type, e.raw]), [[0, "/1797/9/27#"], [2, "/1845/0/0#"]]);
  assert.equal(other.occupation, null);

  // Someone born lately whom nobody says dead may be alive.
  const child = lib.personOf({ mode: "", tree: "exemple", media: [], person: { ...about, birth: "1990", death: null, sheet: { title: "Louis MOREAU", sex: "male", lines: [], parents: [], unions: [], sources: [] } } });
  assert.equal(child.contemporary, true);
});
