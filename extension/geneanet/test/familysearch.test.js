// The person of a page of FamilySearch, from answers of the shape seen on the site on 2026-12-28; the family is invented.
const assert = require("node:assert/strict");
const { readFileSync } = require("node:fs");
const { join } = require("node:path");
const test = require("node:test");
const vm = require("node:vm");
const lib = require("../lib.js");
const { dateOf } = require("../familysearch.js");

const someone = (id, givenPart, familyPart, gender, lifespan, more) => ({ id, gender, lifespan, living: false, name: `${givenPart} ${familyPart}`, nameConclusion: { details: { nameForms: [{ givenPart, familyPart }] } }, ...more });
const event = (formalText, text, place) => ({ details: { date: { formalText, localizedText: text }, place: place && { localizedText: place, originalText: place.toUpperCase() } } });
const jean = someone("AAAA-111", "Jean", "Durand", "MALE", "1872–Décédé");
const card = { ...jean, birth: event("+1872-04-05", "5 avril 1872", "Vertou, Loire-Atlantique, France"), death: { details: { date: null, place: null, deceasedFlag: true } } };
const family = {
  parents: [
    { preferred: false, parent1: someone("AAAA-999", "Autre", "Père", "MALE", "") },
    { preferred: true, parent1: someone("AAAA-222", "Anne", "Moreau", "FEMALE", "1845–Décédée"), parent2: someone("AAAA-333", "Paul", "Durand", "MALE", "Décédé"), children: [{ child: jean }] },
  ],
  spouses: [
    { parent1: jean, parent2: someone("AAAA-444", "Léa", "Petit", "FEMALE", "1874–1950"), event: { type: "MARRIAGE", details: { date: { formalText: "+1895-06-01", localizedText: null, normalizedText: "1 juin 1895", originalText: "1 JUN 1895" }, place: { localizedText: null, normalizedText: "Rezé, France", originalText: "Rezé,France" } } }, children: [{ child: someone("AAAA-555", "Rose", "Durand", "FEMALE", "1990–Vivant", { living: true }) }] },
    // "Add a spouse": nobody.
    { parent1: jean, childrenCount: 0 },
  ],
};

test("dates of GEDCOM X", () => {
  const raw = (formalText, originalText = "mots") => dateOf({ formalText, originalText }).raw;
  assert.deepEqual(["+1811-02-01", "+1811-02", "A+1786", "/+1850", "+1845/"].map((d) => raw(d)), ["/1811/2/1#", "/1811/2/0#", "~/1786/0/0#", "</1850/0/0#", ">/1845/0/0#"]);
  assert.equal(raw("+1730/+1735", "entre 1730 et 1735"), "entre 1730 et 1735");
  assert.equal(raw(null, "un jour"), "un jour");
  assert.equal(dateOf(null).raw, null);
});

test("the person of a page and their family", () => {
  const page = { site: "familysearch", id: "AAAA-111", card, family };
  assert.ok(lib.isShown(page));
  const person = lib.personOf(page);
  assert.deepEqual([person.firstname, person.lastname, person.sex, person.contemporary], ["Jean", "Durand", "male", false]);
  // Dead, without anything else: no event.
  assert.deepEqual(person.events.map((e) => [e.type, e.raw, e.place]), [[0, "/1872/4/5#", "Vertou, Loire-Atlantique, France"]]);
  // By their sex, whatever their order; the parents preferred on the site.
  assert.deepEqual([person.father.n, person.mother.n, person.mother.birth.raw, person.mother.death.raw], ["AAAA-333", "AAAA-222", "/1845/0/0#", null]);
  assert.equal(person.families.length, 1);
  assert.deepEqual([person.families[0].spouse.firstname, person.families[0].children[0].contemporary], ["Léa", true]);
  const { married, marriage } = person.families[0];
  assert.deepEqual([married, marriage.raw, marriage.text, marriage.place], [true, "/1895/6/1#", "1 juin 1895", "Rezé, France"]);
  assert.deepEqual(person.media, []);
  assert.ok(!lib.isShown({ site: "familysearch", id: "AAAA-111" }));
});

test("a parent without a name is nobody", () => {
  const [, couple] = family.parents;
  const unnamed = { id: "AAAA-222", gender: "FEMALE", lifespan: "", living: false, name: "", nameConclusion: null };
  const person = lib.personOf({ site: "familysearch", id: "AAAA-111", card, family: { ...family, parents: [{ ...couple, parent1: unnamed }] } });
  assert.deepEqual([person.father.n, person.mother], ["AAAA-333", null]);
});

test("the portrait, without its signature in the file", () => {
  const base = "https://ps-services-us-east-1-914248642252-tps.s3.amazonaws.com/s3/portraits/abc/original.jpg";
  const portrait = (originalUrl) => ({ id: "tps.portrait.42", portraitUrls: { originalUrl } });
  const read = (url) => lib.personOf({ site: "familysearch", id: "AAAA-111", card, family, portrait: portrait(url) });
  const person = read(`${base}?X-Amz-Signature=secret`);
  assert.deepEqual(person.media.map((m) => [m.key, m.title, m.url]), [["familysearch-42", "Jean Durand", `${base}?X-Amz-Signature=secret`]]);
  const [media] = lib.describe([person], [{ key: "familysearch-42", state: "done", type: "image/jpeg" }], new Date(0)).people[0].media;
  assert.deepEqual([media.url, media.file], [base, "images/familysearch-42.jpg"]);
  // Nowhere else than where the site keeps them.
  assert.deepEqual(read("https://example.com/original.jpg").media, []);
});

test("the page keeps what it receives, and asks nothing", async () => {
  const listeners = {};
  const asked = [];
  class Request {
    addEventListener(name, listener) { this.loaded = listener; }
    send() { Object.assign(this, { status: 200, responseType: "", responseText: JSON.stringify(family), responseURL: this.url }); this.loaded(); }
  }
  const window = {
    XMLHttpRequest: Request,
    fetch: async (url) => { asked.push(url); return { ok: true, url, clone: () => ({ json: async () => card }), json: async () => card }; },
  };
  const location = { pathname: "/fr/tree/person/details/AAAA-111" };
  let answer;
  const document = { addEventListener: (name, listener) => (listeners[name] = listener), dispatchEvent: (event) => (answer = JSON.parse(event.detail)) };
  class CustomEvent { constructor(name, { detail }) { this.detail = detail; } }
  vm.runInNewContext(readFileSync(join(__dirname, "../familysearch-page.js"), "utf8"), { window, document, location, CustomEvent, URL });
  const ask = () => (listeners["saga-geneanet-ask"](), answer);
  assert.equal(ask().loading, true);
  const base = "https://www.familysearch.org/service/tree/tree-data";
  // The page has its own answer whole.
  assert.equal((await (await window.fetch(`${base}/v8/person/AAAA-111/card?x=true`)).json()).id, "AAAA-111");
  const request = new Request();
  request.url = `${base}/r9/family-members/person/AAAA-111?includePhotos=true`;
  request.send();
  await new Promise(setImmediate);
  const page = ask();
  assert.equal(page.loading, false);
  assert.equal(lib.personOf(page).father.n, "AAAA-333");
  assert.equal(asked.length, 1);
  // Another page of the site shows nobody.
  location.pathname = "/fr/search";
  assert.deepEqual([ask().id, ask().loading], [null, false]);
});
