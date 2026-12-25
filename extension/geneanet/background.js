// Keeps the people the person looks at while recording, and fetches their images one at a time.

// The time between two images, drawn between these two: the pace of Saga's own downloads (`Pace` of crates/saga-calc/src/tool/recordimagebatch.rs).
const SHORTEST = 1000;
const LONGEST = 5000;
// Leave the site after this many failures in a row.
const FAILURES = 3;

const state = {
  recording: false,
  // "Finish" was clicked: the file is saved once the images are there.
  finishing: false,
  // The site refused, or failed too often: nothing more is asked until the person says so.
  stopped: null,
  // What the page last seen says: "own", "other" (not their tree, or not signed in).
  page: null,
  error: null,
};
let people = new Map();
// The images without their bytes, which stay in the store.
let images = new Map();
let fetching = false;
let tab = null;

const light = ({ blob, ...image }) => image;
const waiting = () => [...images.values()].filter((image) => image.state === "waiting");
const pause = (time) => new Promise((resolve) => setTimeout(resolve, time));

const ready = (async () => {
  people = new Map((await Store.all("people")).map((p) => [p.key, p]));
  images = new Map((await Store.all("images")).map((i) => [i.key, light(i)]));
  const kept = await browser.storage.local.get(["recording", "finishing"]);
  state.recording = Boolean(kept.recording);
  state.finishing = Boolean(kept.finishing);
  badge();
  next();
})();

const badge = () => {
  browser.browserAction.setBadgeText({ text: state.recording ? String(people.size) : "" });
  browser.browserAction.setBadgeBackgroundColor({ color: state.stopped ? "#b3261e" : "#2f6f5e" });
};

const setRecording = async (recording, finishing) => {
  Object.assign(state, { recording, finishing });
  await browser.storage.local.set({ recording, finishing });
  badge();
};

const keepImage = async (image) => {
  await Store.put("images", image);
  images.set(image.key, light(image));
};

const see = async (page, from) => {
  if (!state.recording) return;
  if (!SagaGeneanet.isOwnTree(page)) {
    state.page = "other";
    return;
  }
  state.page = "own";
  tab = from ?? tab;
  if (!page.person) return;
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

const cached = async (url) => {
  if (tab === null || new URL(url).hostname !== "gw.geneanet.org") return null;
  try {
    return (await browser.tabs.sendMessage(tab, { type: "cached", url })) ?? null;
  } catch {
    return null;
  }
};

const download = async (url) => {
  const answer = await fetch(url, { credentials: "include" });
  const verdict = SagaGeneanet.verdict(answer.status, answer.headers.get("content-type"));
  return { verdict, status: answer.status, blob: verdict === "ok" ? await answer.blob() : null };
};

// Fetch the images that wait, one after the other; then save the file, if the person asked for it.
const next = async () => {
  if (fetching) return;
  fetching = true;
  let failures = 0;
  while (!state.stopped && waiting().length > 0) {
    const image = waiting()[0];
    const there = await cached(image.url);
    if (there && SagaGeneanet.extensionOf(there.type)) {
      await keepImage({ ...image, state: "done", type: there.type, size: there.size, blob: there });
      continue;
    }
    let got;
    try {
      got = await download(image.url);
    } catch (error) {
      got = { verdict: "failed", status: String(error) };
    }
    // The person may have erased everything meanwhile.
    if (!images.has(image.key)) continue;
    if (got.verdict === "ok") {
      failures = 0;
      await keepImage({ ...image, state: "done", type: got.blob.type, size: got.blob.size, blob: got.blob });
    } else if (got.verdict === "refused") {
      state.stopped = { why: "refused", status: got.status };
    } else {
      await keepImage({ ...image, state: "failed", error: String(got.status) });
      failures = got.verdict === "missing" ? 0 : failures + 1;
      if (failures >= FAILURES) state.stopped = { why: "failed", status: got.status };
    }
    badge();
    if (!state.stopped && waiting().length > 0) await pause(SHORTEST + Math.random() * (LONGEST - SHORTEST));
  }
  fetching = false;
  if (state.finishing && waiting().length === 0) await save();
};

const save = async () => {
  const now = new Date();
  const file = SagaGeneanet.archive(await Store.all("people"), await Store.all("images"), now);
  const url = URL.createObjectURL(file);
  state.error = null;
  try {
    const day = now.toISOString().slice(0, 10);
    await browser.downloads.download({ url, filename: `saga-geneanet-${day}.tar`, conflictAction: "uniquify", saveAs: false });
  } catch (error) {
    state.error = String(error);
  }
  // The browser reads the file after the answer.
  setTimeout(() => URL.revokeObjectURL(url), 600000);
  await setRecording(false, false);
};

const erase = async () => {
  people.clear();
  images.clear();
  state.stopped = null;
  state.page = null;
  await setRecording(false, false);
  await Store.clear("people");
  await Store.clear("images");
};

const retry = async () => {
  for (const image of [...images.values()].filter((i) => i.state === "failed")) {
    await keepImage({ ...image, state: "waiting", error: null });
  }
  state.stopped = null;
  badge();
  next();
};

const summary = () => {
  const count = (wanted) => [...images.values()].filter((image) => image.state === wanted).length;
  return { ...state, people: people.size, done: count("done"), waiting: count("waiting"), failed: count("failed") };
};

const ACTIONS = {
  start: () => setRecording(true, false),
  finish: async () => {
    await setRecording(false, true);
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
  await ACTIONS[message.type]?.();
  return summary();
});
