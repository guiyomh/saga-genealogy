// Write the recording that the tests of Saga read, made by the extension's own code: `just extension-fixture`. The family is invented.
const { writeFileSync } = require("node:fs");
const { join } = require("node:path");
const lib = require("../lib.js");

const deposits = "//gw.geneanet.org/public/img/media/deposits/aa/bb";
const actes = "//www.geneanet.org/public/img/actes/pictures/aa/bb";
const media = (doc_id, doc_part_id, doc_type, doc_title, doc_date, original) => ({ doc_id, doc_part_id, doc_type, doc_title, doc_date, doc_images: { original } });

const birth = media(10, 0, "acte", "Acte de naissance", "18720405", `${actes}/10/10.jpg`);
const marriage = media(11, 0, "acte", "Acte de mariage", "18950601", `${actes}/11/11.jpg`);
const portrait = media(12, 200, "media_portrait", "Jean en 1900", "19000000", `${deposits}/200/normal.jpg?t=1`);
const group = media(13, 300, "media_photogroupe", "IMAG1", null, `${deposits}/300/normal.jpg?t=2`);
const lost = media(14, 400, "media_autre", "Perdu", null, `${deposits}/400/normal.jpg`);
const school = media(15, 500, "media_autre", "École", null, `${deposits}/500/normal.jpg`);
const wrongYear = media(17, 0, "acte", "Acte de mariage", "18130317", `${actes}/17/17.jpg`);
const stranger = media(16, 600, "media_autre", "Voisin", null, `${deposits}/600/normal.jpg`);

const person = (index, firstname, lastname, more, list) => ({
  tree: "exemple",
  person: { index, n: lastname.toLowerCase(), p: firstname.toLowerCase(), oc: 0, firstname, lastname, sex: "", ...more },
  media: list,
});

// What the tree's panel says, as page.js reads it.
const said = (raw, place = null, text = null, source = null) => ({ raw, text, place, source });
const relative = (index, firstname, lastname, sex, birth, death, more) => ({ index, n: lastname.toLowerCase(), p: firstname.toLowerCase(), lastname, firstname, sex, contemporary: false, birth: birth ?? said(null), death: death ?? said(null), ...more });
const paul = relative(5, "Paul", "DURAND", "male", said("~/1840/0/0#", "Vertou, 44120, Loire-Atlantique, Pays de la Loire, France"));
const anne = relative(6, "Anne", "MOREAU", "female", null, said(">/1880/0/0#"));
const lea = relative(2, "Léa", "PETIT", "female");
const jean = relative(1, "Jean", "DURAND", "male", said("/1872/4/5#"));
const rose = relative(7, "Rose", "DURAND", "female", said("/1990/2/3#"), null, { contemporary: true });
const wedding = { married: true, marriage: said("/1895/6/1#", "Rezé, 44400, Loire-Atlantique, Pays de la Loire, France", null, "Mariages de Rezé, vue 12"), divorced: false, divorce: said(null), children: [rose] };

const people = [
  person(1, "Jean", "DURAND", {
    sex: "male",
    father: paul,
    mother: anne,
    occupation: "Cultivateur",
    events: [
      { type: 0, name: "naissance", ...said("/1872/4/5#", "Vertou, 44120, Loire-Atlantique, Pays de la Loire, France", "5 avril 1872", "Naissances de Vertou, acte 27") },
      { type: 100, name: "mariage", ...said("/1895/6/1#") },
      { type: 2, name: "décès", ...said("(vers la Toussaint)", null, "vers la Toussaint") },
    ],
    families: [{ spouse: lea, ...wedding }],
    birth: "/1872/4/5#", spouses: [lea], portrait: `http:${deposits}/200/medium.jpg?t=1`,
  }, [birth, marriage, group, portrait, lost]),
  person(2, "Léa", "PETIT", { sex: "female", events: [], families: [{ spouse: jean, ...wedding }], spouses: [jean] }, [marriage, group, wrongYear]),
  person(3, "Zoé", "DURAND", {}, [school]),
  person(4, "Ulysse", "INCONNU", {}, [stranger]),
  person(5, "Paul", "DURAND", {}, []),
].map(lib.personOf);

const imagesOf = (people) =>
  [...new Set(people.flatMap((p) => p.media.map((m) => m.key)))].map((key) => ({
    key,
    state: key === "14-400" ? "failed" : "done",
    type: "image/jpeg",
    blob: new Blob([`JPEG of ${key}`]),
  }));

const write = async (name, people, family) => {
  const bytes = await lib.archive(people, imagesOf(people), new Date("2026-12-25T12:00:00Z"), family).arrayBuffer();
  writeFileSync(join(__dirname, "../../../crates/saga-calc/tests/data", name), new Uint8Array(bytes));
};

write("geneanet.tar", people);

// One person, as the extension sends them to Saga: Jean, whom the tree of the tests has, and his mother, whom it has not.
write("geneanet-jean.tar", [people[0]]);
write("geneanet-anne.tar", [
  lib.personOf(person(6, "Anne", "MOREAU", {
    sex: "female",
    events: [{ type: 0, name: "naissance", ...said("/1845/2/11#", "Vertou, 44120, Loire-Atlantique, Pays de la Loire, France") }, { type: 2, name: "décès", ...said(">/1880/0/0#") }],
    families: [{ spouse: paul, married: true, marriage: said("/1870/11/8#"), divorced: false, divorce: said(null), children: [jean] }],
    spouses: [paul],
  }, [])),
], false);

// Marie, of FamilySearch, whose relatives have an identifier and no page address.
const known = (id, givenPart, familyPart, gender, lifespan) => ({ id, gender, lifespan, living: false, name: `${givenPart} ${familyPart}`, nameConclusion: { details: { nameForms: [{ givenPart, familyPart }] } } });
const marie = known("AAAA-111", "Marie", "Durand", "FEMALE", "1898–1970");
const happened = (formalText, place) => ({ details: { date: { formalText, localizedText: formalText }, place: { localizedText: place } } });
write("familysearch-marie.tar", [
  lib.personOf({
    site: "familysearch",
    id: marie.id,
    card: { ...marie, birth: happened("+1898-03-02", "Vertou, Loire-Atlantique, France"), death: happened("+1970/", "Nantes, Loire-Atlantique, France") },
    family: {
      parents: [{ preferred: true, parent1: known("AAAA-222", "Jean", "Durand", "MALE", "1872–1939"), parent2: known("AAAA-333", "Léa", "Petit", "FEMALE", "1874–1950"), children: [{ child: marie }] }],
      spouses: [{ event: { type: "MARRIAGE", ...happened("+1920-04-16", "Rezé, Loire-Atlantique, France") }, parent1: known("AAAA-444", "Louis", "Moreau", "MALE", "1890–1960"), parent2: marie, children: [{ child: known("AAAA-555", "Rose", "Moreau", "FEMALE", "1921–1999") }] }],
    },
  }),
]);
