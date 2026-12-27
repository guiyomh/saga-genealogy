// Run by `just extension-test`. The family is invented.
const test = require("node:test");
const assert = require("node:assert");
const { execFileSync } = require("node:child_process");
const { mkdtempSync, writeFileSync, readFileSync } = require("node:fs");
const { join } = require("node:path");
const { tmpdir } = require("node:os");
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

test("only one's own tree", () => {
  assert.ok(lib.isOwnTree(page));
  assert.ok(!lib.isOwnTree({ ...page, mode: "" }));
  assert.ok(!lib.isOwnTree({}));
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
  assert.deepEqual(chrome.host_permissions, firefox.permissions.filter((p) => p.startsWith("https:")));
});
