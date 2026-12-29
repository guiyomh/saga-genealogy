// Run by `just extension-test`. The window of the extension, on an imitation of the browser. The family is invented.
const test = require("node:test");
const assert = require("node:assert");
const { readFileSync } = require("node:fs");
const { join } = require("node:path");
const { runInNewContext } = require("node:vm");

const read = (name) => readFileSync(join(__dirname, "..", name), "utf8");

class FakeElement {
  constructor(tag) {
    Object.assign(this, { tag, children: [], listeners: {} });
  }
  append(...inside) {
    this.children.push(...inside);
  }
  replaceChildren(...inside) {
    this.children = inside;
  }
  addEventListener(type, listener) {
    this.listeners[type] = listener;
  }
  click() {
    return this.listeners.click();
  }
  buttons() {
    const inside = this.children.filter((child) => child instanceof FakeElement);
    return [...(this.tag === "button" ? [this] : []), ...inside.flatMap((child) => child.buttons())];
  }
  // The keys of the texts stand for the texts.
  says(key) {
    return this.children.some((child) => (child instanceof FakeElement ? child.says(key) : child === key));
  }
}

const KEY = "exemple/7";
const settled = () => new Promise((done) => setTimeout(done, 10));

// The window, opened on a person of whom the tree says it all already.
const open = async (sent) => {
  const asked = [];
  const elements = {};
  const state = { recording: false, people: 0, done: 0, waiting: 0, failed: 0, sending: null, sent };
  const visited = {
    page: "person",
    person: { key: KEY, tree: "exemple", firstname: "Jean", lastname: "DURAND", sex: "male", images: 0 },
    saga: { status: "ok", tree: "tree", known: "yes", more: [], images: 0 },
  };
  const sendMessage = async (message) => {
    asked.push(message);
    if (message.type === "visit") return visited;
    if (message.type === "send") Object.assign(state, { sending: { key: message.key, done: 0, total: 0 }, sent: null });
    return { ...state };
  };
  const browser = {
    i18n: { getMessage: (key) => key, getUILanguage: () => "en" },
    runtime: { sendMessage },
    tabs: { query: async () => [{ id: 3 }] },
  };
  const document = {
    createElement: (tag) => new FakeElement(tag),
    getElementById: (id) => (elements[id] ??= new FakeElement(id)),
    documentElement: {},
  };
  runInNewContext(read("popup.js"), { browser, document, setInterval: () => {} });
  await settled();
  const main = elements.main;
  return { main, sends: () => asked.filter((message) => message.type === "send").map((message) => ({ ...message })), again: () => main.buttons().find((one) => one.says("sendAgain")) };
};

test("someone sent already is sent again by one click, as the first time", async () => {
  const { main, sends, again } = await open({ key: KEY, status: "ok", missing: 0, family: false, images: true });
  assert.ok(main.says("sentTitle"));
  await again().click();
  assert.deepEqual(sends(), [{ type: "send", tab: 3, key: KEY, family: false, images: true }]);
  assert.ok(main.says("sending"));
});

test("a failure is told, and the person may be sent again, even when the tree says it all", async () => {
  const { main, sends, again } = await open({ key: KEY, status: "closed", family: true, images: true });
  assert.ok(main.says("notSent"));
  await again().click();
  assert.equal(sends().length, 1);
});

test("nothing is offered when the tree says it all and nobody was sent", async () => {
  const { main } = await open(null);
  assert.ok(main.says("nothingMore"));
  assert.deepEqual(main.buttons(), []);
});
