// Keeps the people the person looks at while recording, and fetches their images one at a time.
// Chrome stops this script when it has nothing to do, and starts it again at the next message: what must last is in the storage.

// The time between two images, drawn between these two: the pace of Saga's own downloads (`Pace` of crates/saga-calc/src/tool/recordimagebatch.rs).
const SHORTEST = 1000;
const LONGEST = 5000;
// Leave the site after this many failures in a row.
const FAILURES = 3;
// Chrome stops the script after 30 seconds without a call to the browser, even while an image comes.
const AWAKE = 20000;

const state = {
  recording: false,
  // "Finish" was clicked: the file is saved once the images are there.
  finishing: false,
  // The site refused, or failed too often: nothing more is asked until the person says so.
  stopped: null,
  // Whether the page last seen shows a person: "person", "none" (nobody, or someone Geneanet hides).
  page: null,
  error: null,
};
const LASTING = ["recording", "finishing", "stopped", "page"];
let people = new Map();
// The images without their bytes, which stay in the store.
let images = new Map();
let fetching = false;
let tab = null;

const light = ({ blob, ...image }) => image;
const waiting = () => [...images.values()].filter((image) => image.state === "waiting");
// The person being sent to Saga, and what became of the last one.
let sending = null;
let sent = null;
const pause = (time) => new Promise((resolve) => setTimeout(resolve, time));

const ready = (async () => {
  people = new Map((await Store.all("people")).map((p) => [p.key, p]));
  images = new Map((await Store.all("images")).map((i) => [i.key, light(i)]));
  Object.assign(state, await browser.storage.local.get(LASTING));
  badge();
  next();
})();

// "action" is Chrome's name for it.
const icon = browser.action ?? browser.browserAction;
const badge = () => {
  icon.setBadgeText({ text: state.recording ? String(people.size) : "" });
  icon.setBadgeBackgroundColor({ color: state.stopped ? "#b3261e" : "#2f6f5e" });
};

const change = async (values) => {
  Object.assign(state, values);
  await browser.storage.local.set(values);
  badge();
};

const keepImage = async (image) => {
  await Store.put("images", image);
  images.set(image.key, light(image));
};

const see = async (page, from) => {
  if (!state.recording) return;
  if (!SagaGeneanet.isShown(page)) {
    await change({ page: "none" });
    return;
  }
  await change({ page: "person" });
  tab = from ?? tab;
  const person = SagaGeneanet.personOf(page);
  await Store.put("people", person);
  people.set(person.key, person);
  for (const media of person.media) {
    if (!images.has(media.key)) {
      await keepImage({ key: media.key, url: media.url, title: media.title, state: "waiting" });
    }
  }
  badge();
  next();
};

const cached = async (url, tab) => {
  if (tab === null || new URL(url).hostname !== "gw.geneanet.org") return null;
  try {
    const data = await browser.tabs.sendMessage(tab, { type: "cached", url });
    return data ? await (await fetch(data)).blob() : null;
  } catch {
    return null;
  }
};

// One request at a time to the site, whoever asks, with a pause between two.
let turn = Promise.resolve();
let last = 0;
const download = (url) => {
  const mine = turn.then(async () => {
    await pause(Math.max(0, last + SHORTEST + Math.random() * (LONGEST - SHORTEST) - Date.now()));
    try {
      return await ask(url);
    } catch (error) {
      return { verdict: "failed", status: String(error), blob: null };
    } finally {
      last = Date.now();
    }
  });
  turn = mine;
  return mine;
};

const ask = async (url) => {
  const answer = await fetch(url, { credentials: "include" });
  const verdict = SagaGeneanet.verdict(answer.status, answer.headers.get("content-type"));
  return { verdict, status: answer.status, blob: verdict === "ok" ? await answer.blob() : null };
};

// Chrome lets the script live while this runs.
const awake = async (work) => {
  const timer = setInterval(() => browser.runtime.getPlatformInfo(), AWAKE);
  try {
    return await work();
  } finally {
    clearInterval(timer);
  }
};

// Fetch the images that wait, one after the other; then save the file, if the person asked for it.
const next = async () => {
  if (fetching) return;
  fetching = true;
  try {
    await awake(fetchWaiting);
  } finally {
    fetching = false;
  }
  if (state.finishing && waiting().length === 0) await save();
};

const fetchWaiting = async () => {
  let failures = 0;
  while (!state.stopped && waiting().length > 0) {
    const image = waiting()[0];
    const there = await cached(image.url, tab);
    if (there && SagaGeneanet.extensionOf(there.type)) {
      await keepImage({ ...image, state: "done", type: there.type, size: there.size, blob: there });
      continue;
    }
    const got = await download(image.url);
    // The person may have erased everything meanwhile.
    if (!images.has(image.key)) continue;
    if (got.verdict === "ok") {
      failures = 0;
      await keepImage({ ...image, state: "done", type: got.blob.type, size: got.blob.size, blob: got.blob });
    } else if (got.verdict === "refused") {
      await change({ stopped: { why: "refused", status: got.status } });
    } else {
      await keepImage({ ...image, state: "failed", error: String(got.status) });
      failures = got.verdict === "missing" ? 0 : failures + 1;
      if (failures >= FAILURES) await change({ stopped: { why: "failed", status: got.status } });
    }
    badge();
  }
};

// The images of one person, from the recording, the browser's cache or the site.
const imagesOf = async (person, from) => {
  const kept = new Map((await Store.all("images")).map((image) => [image.key, image]));
  const got = [];
  for (const media of person.media) {
    let image = kept.get(media.key);
    if (image?.state !== "done") {
      image = { key: media.key, state: "failed" };
      let blob = await cached(media.url, from);
      if (!blob && !state.stopped) {
        const answer = await download(media.url);
        blob = answer.blob;
        if (answer.verdict === "refused") await change({ stopped: { why: "refused", status: answer.status } });
      }
      if (blob && SagaGeneanet.extensionOf(blob.type)) image = { key: media.key, state: "done", type: blob.type, blob };
    }
    got.push(image);
    sending.done += 1;
  }
  return got;
};

// Send the person of the tab to Saga, with their relatives and their images or not.
const send = async ({ tab: from, key, family, images }) => {
  if (sending) return;
  sent = null;
  // Before anything is waited for: the popup is told at once.
  sending = { key, done: 0, total: 0 };
  const became = (status, more) => (sent = { key, family, images, status, ...more });
  try {
    const page = await readTab(from);
    const person = page && SagaGeneanet.isShown(page) ? SagaGeneanet.personOf(page) : null;
    // The page is gone, or shows someone else since.
    if (person?.key !== key) return became("failed");
    if (!images) person.media = [];
    sending.total = person.media.length;
    await awake(async () => {
      const got = await imagesOf(person, from);
      const answer = await Link.send(SagaGeneanet.archive([person], got, new Date(), family));
      became(answer.status, { missing: got.filter((image) => image.state !== "done").length });
    });
  } catch (error) {
    became("failed", { error: String(error) });
  } finally {
    sending = null;
  }
};

const readTab = async (from) => {
  try {
    return await browser.tabs.sendMessage(from, { type: "read" });
  } catch {
    // Another site, or a page opened before the extension was there.
    return null;
  }
};

// Who is on the page of the tab, for the popup, and what Saga says of them.
const visit = async ({ tab: from }) => {
  const page = await readTab(from);
  if (!page) return { page: "elsewhere", saga: await Link.state() };
  if (page.unread) return { page: "unread", saga: await Link.state() };
  if (!SagaGeneanet.isShown(page)) return { page: "none", saga: await Link.state() };
  const person = SagaGeneanet.personOf(page);
  // Without "le" and "(vendredi)".
  const said = (type) => person.events.find((event) => event.type === type)?.text?.replace(/\s*\([^)]*\)/g, "").replace(/^(le|on)\s+/i, "");
  const saga = await Link.look(SagaGeneanet.archive([person], [], new Date()));
  const { key, tree, firstname, lastname, sex, media } = person;
  return { page: "person", person: { key, tree, firstname, lastname, sex, images: media.length, birth: said(0), death: said(2) }, saga };
};

const save = async () => {
  state.error = null;
  try {
    const url = await Archive.url();
    const day = new Date().toISOString().slice(0, 10);
    await browser.downloads.download({ url, filename: `saga-geneanet-${day}.tar`, conflictAction: "uniquify", saveAs: false });
  } catch (error) {
    state.error = String(error);
  }
  await change({ recording: false, finishing: false });
};

const erase = async () => {
  people.clear();
  images.clear();
  await change({ recording: false, finishing: false, stopped: null, page: null });
  await Store.clear("people");
  await Store.clear("images");
};

const retry = async () => {
  for (const image of [...images.values()].filter((i) => i.state === "failed")) {
    await keepImage({ ...image, state: "waiting", error: null });
  }
  await change({ stopped: null });
  next();
};

const summary = () => {
  const count = (wanted) => [...images.values()].filter((image) => image.state === wanted).length;
  return { ...state, sending, sent, people: people.size, done: count("done"), waiting: count("waiting"), failed: count("failed") };
};

const ACTIONS = {
  start: () => change({ recording: true, finishing: false }),
  finish: async () => {
    await change({ recording: false, finishing: true });
    next();
  },
  save,
  erase,
  retry,
  state: () => {},
};

browser.runtime.onMessage.addListener(async (message, sender) => {
  await ready;
  if (message.type === "page") return see(message.page, sender.tab?.id);
  if (message.type === "visit") return visit(message);
  if (message.type === "pair") return Link.pair(message.code);
  // The popup follows it in the state: it may be closed meanwhile.
  if (message.type === "send") send(message);
  await ACTIONS[message.type]?.();
  return summary();
});

// So that Chrome starts this script with the browser, for the images that still wait.
browser.runtime.onStartup.addListener(() => {});
