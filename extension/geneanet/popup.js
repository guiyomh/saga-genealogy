// The window of the extension: above, the person of the page and Saga; below, the trace.
const text = (key, ...values) => browser.i18n.getMessage(key, values.map(String));
const element = (id) => document.getElementById(id);
const message = (type, more = {}) => browser.runtime.sendMessage({ type, ...more });

// An element of that tag, with its class, its text and what is in it.
const make = (tag, name, content = "", ...inside) => {
  const made = document.createElement(tag);
  if (name) made.className = name;
  made.append(content, ...inside);
  return made;
};

const button = (key, action, main) => {
  const made = make("button", main ? "main" : "", text(key));
  made.addEventListener("click", action);
  return made;
};

// ---- The person and Saga ---------------------------------------------

let tab = null;
// What background.js says of the page and of Saga: null while it looks.
let visited = null;
let wrong = "";
const wanted = { family: true, images: true };
let drawn = null;

const visit = async () => {
  visited = await message("visit", { tab });
};

const links = {
  ok: (saga) => text("linked", saga.tree),
  noTree: () => text("linkedNoTree"),
  unpaired: () => text("unlinked"),
  closed: () => text("closed"),
};

const pairing = () => {
  const input = make("input");
  Object.assign(input, { inputMode: "numeric", autocomplete: "off", maxLength: 7, required: true });
  const form = make("form", "", make("h1", "", text("pairTitle")), make("p", "", text("pairHow")), make("label", "", text("pairCode"), input), make("p", "warning", wrong), button("pair", () => {}, true), make("p", "small", text("pairNote")));
  form.addEventListener("submit", async (event) => {
    event.preventDefault();
    const { status } = await message("pair", { code: input.value.replace(/\D/g, "") });
    wrong = status === "ok" ? "" : text({ code: "pairWrong", version: "version" }[status] ?? "pairClosed");
    if (status === "ok") {
      // "Saga is looking for this person": the page may take a moment to answer.
      visited = null;
      draw(await message("state"), true);
      await visit();
    }
    draw(await message("state"), true);
  });
  return [form];
};

const gendered = (key, sex) => text(`${key}_${["male", "female"].includes(sex) ? sex : "other"}`);

// The images of the page that the user's tree may not have.
const newImages = ({ person, saga }) => Math.max(person.images - (saga.images ?? 0), 0);

const hasNothingNew = (seen) => seen.saga.known === "yes" && seen.saga.more.length === 0 && newImages(seen) === 0;

const answerOf = (seen) => {
  const { person, saga } = seen;
  if (saga.known === "yes") {
    const said = [saga.more.length > 0 ? text("more", saga.more.join(", ").toLowerCase()) : text("sameFacts")];
    if (newImages(seen) > 0) said.push(text("newImages", newImages(seen)));
    return [gendered("known", person.sex), hasNothingNew(seen) ? text("nothingMore") : said.join(" ")];
  }
  if (saga.known === "maybe") return [gendered("maybe", person.sex), text("maybeWho", [saga.name, saga.years].filter(Boolean).join(", "))];
  if (saga.known === "no") return [gendered("new", person.sex), saga.relation ? text("relation", saga.relation) : text("noRelation")];
  return [text("unknown"), ""];
};

const tick = (name, label) => {
  const input = make("input");
  Object.assign(input, { type: "checkbox", checked: wanted[name] });
  input.addEventListener("change", () => (wanted[name] = input.checked));
  return make("label", "", input, label);
};

const box = (name, title, under) => make("div", `box ${name}`, make("strong", "", title), make("p", "", under));

const presence = ({ person }) => {
  const initials = [person.firstname, person.lastname].map((name) => name?.trim()[0] ?? "").join("").toUpperCase();
  const life = [person.birth, person.death].filter(Boolean).join(" – ");
  return [
    make("p", "small", text("onPage", person.tree)),
    make("div", "who", make("div", "initials", initials), make("div", "", make("h1", "", [person.firstname, person.lastname].filter(Boolean).join(" ")), make("p", "", life))),
  ];
};

// The answer of background.js says at once that the person is being sent.
const send = (choice) => async () => draw(await message("send", { tab, key: visited.person.key, ...choice }), true);

const personParts = (state) => {
  const { person, saga } = visited;
  const parts = presence(visited);
  const mine = (what) => what?.key === person.key;
  if (mine(state.sending)) {
    const { done, total } = state.sending;
    return [...parts, box("", text("sending"), total > 0 ? text("sendingImages", done, total) : "")];
  }
  const sent = mine(state.sent) ? state.sent : null;
  const failed = sent && sent.status !== "ok";
  // They may have said no in Saga, or changed their tree since: sent at once, as the first time, even when the tree says it all.
  const again = () => button("sendAgain", send({ family: sent.family, images: sent.images }));
  if (sent && !failed) {
    return [...parts, box("done", text("sentTitle"), [text("sentHow"), sent.missing > 0 ? text("sentMissing", sent.missing) : ""].join(" ")), again()];
  }
  const warning = make("p", "warning", failed ? text("notSent") : "");
  if (hasNothingNew(visited)) return [...parts, box("done", ...answerOf(visited)), ...(failed ? [warning, again()] : [])];
  const first = button({ yes: saga.more.length > 0 ? "enrich" : "compareImages", no: "create" }[saga.known] ?? "sendIt", send(wanted), true);
  first.disabled = Boolean(state.sending);
  const ticks = make("div", "ticks", tick("family", text("withFamily")));
  if (person.images > 0) ticks.append(tick("images", person.images === 1 ? text("withImage") : text("withImages", person.images)));
  return [
    ...parts,
    box("", ...answerOf(visited)),
    ticks,
    warning,
    first,
    make("p", "small", text("sagaShows")),
  ];
};

const partsOf = (state) => {
  if (!visited) return [make("p", "", text("looking"))];
  const { page, saga } = visited;
  if (saga.status === "unpaired") return pairing();
  if (saga.status === "version") return [make("p", "warning", text("version"))];
  if (saga.status === "noTree") return [make("h1", "", text("noTreeTitle")), make("p", "", text("noTreeHow"))];
  if (saga.status !== "ok") return [make("h1", "", text("closedTitle")), make("p", "", text("closedHow")), make("p", "", text("closedTrace"))];
  if (page === "elsewhere") return [make("p", "", text("elsewhere"))];
  if (page === "unread") return [make("p", "", text("unread"))];
  if (page === "none") return [make("p", "", text("noPerson"))];
  return personParts(state);
};

const draw = (state, again) => {
  // Not drawn anew when nothing changed: the user may be typing the code.
  const now = JSON.stringify([visited, state.sending, state.sent, wrong]);
  if (now === drawn && !again) return;
  drawn = now;
  const saga = visited?.saga;
  element("link").textContent = links[saga?.status]?.(saga) ?? "";
  element("link").className = ["ok", "noTree"].includes(saga?.status) ? "on" : "";
  element("main").replaceChildren(...partsOf(state));
};

// ---- The trace --------------------------------------------------------

let shown = null;
let erasing = false;

const act = (type) => async () => {
  erasing = false;
  show(await message(type));
};

const eraseButtons = (state) => {
  const change = (value) => () => {
    erasing = value;
    shown = null;
    show(state);
  };
  return erasing ? [button("eraseYes", act("erase")), button("eraseNo", change(false))] : [button("erase", change(true))];
};

const buttonsFor = (state) => {
  if (state.recording) return [button("finish", act("finish"), true)];
  if (state.finishing) return [button("saveNow", act("save"))];
  if (state.people === 0) return [button("start", act("start"))];
  return [button("save", act("save"), true), button("resume", act("start")), ...eraseButtons(state)];
};

const show = (state) => {
  draw(state);
  const now = JSON.stringify(state);
  if (now === shown) return;
  shown = now;
  const idle = !state.recording && !state.finishing && state.people === 0;
  element("trace-title").textContent = text(idle ? "traceTitle" : state.recording ? "traceOn" : "traceDone");
  element("status").textContent = idle ? "" : text(state.recording ? "recording" : "recorded", state.people);
  const total = state.done + state.waiting + state.failed;
  element("images").textContent = total > 0 ? text("images", state.done, total) : "";
  element("progress").hidden = total === 0;
  element("progress").max = Math.max(total, 1);
  element("progress").value = state.done + state.failed;
  const warnings = [];
  if (state.recording && state.page === "none") warnings.push(text("nobody"));
  if (state.stopped) warnings.push(text(state.stopped.why === "refused" ? "refused" : "failing", state.stopped.status));
  else if (state.failed > 0) warnings.push(text("failed", state.failed));
  if (state.error) warnings.push(text("notSaved", state.error));
  element("warning").textContent = warnings.join(" ");
  const retry = state.stopped || state.failed > 0 ? [button("retry", act("retry"))] : [];
  element("buttons").replaceChildren(...buttonsFor(state), ...retry);
  element("note").textContent = idle ? text("traceHow") : state.recording ? text("howTo") : state.finishing ? text("finishing") : "";
};

// ---- Both -------------------------------------------------------------

document.documentElement.lang = browser.i18n.getUILanguage();
document.title = text("name");
const refresh = async () => show(await message("state"));

const start = async () => {
  [{ id: tab }] = await browser.tabs.query({ active: true, currentWindow: true });
  await refresh();
  setInterval(refresh, 500);
  await visit();
  await refresh();
  // Saga may be opened, or its tree, while this window is shown.
  setInterval(async () => {
    if (["closed", "noTree"].includes(visited?.saga.status)) await visit();
  }, 2000);
};
start();
