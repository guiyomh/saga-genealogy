const text = (key, ...values) => browser.i18n.getMessage(key, values.map(String));
const element = (id) => document.getElementById(id);
let shown = null;
let erasing = false;

const act = async (type) => {
  erasing = false;
  show(await browser.runtime.sendMessage({ type }));
};

const button = (key, action, main) => {
  const made = document.createElement("button");
  made.textContent = text(key);
  made.className = main ? "main" : "";
  made.addEventListener("click", typeof action === "string" ? () => act(action) : action);
  return made;
};

const eraseButtons = (state) => {
  const change = (value) => () => {
    erasing = value;
    shown = null;
    show(state);
  };
  return erasing ? [button("eraseYes", "erase"), button("eraseNo", change(false))] : [button("erase", change(true))];
};

const buttonsFor = (state) => {
  if (state.recording) return [button("finish", "finish", true)];
  if (state.finishing) return [button("saveNow", "save")];
  if (state.people === 0) return [button("start", "start", true)];
  return [button("save", "save", true), button("resume", "start"), ...eraseButtons(state)];
};

const show = (state) => {
  const now = JSON.stringify(state);
  if (now === shown) return;
  shown = now;
  element("status").textContent = state.recording
    ? text("recording", state.people)
    : state.finishing
      ? text("finishing")
      : state.people > 0
        ? text("recorded", state.people)
        : text("intro");
  const total = state.done + state.waiting + state.failed;
  element("images").textContent = total > 0 ? text("images", state.done, total) : "";
  element("progress").hidden = total === 0;
  element("progress").max = Math.max(total, 1);
  element("progress").value = state.done + state.failed;
  const warnings = [];
  if (state.recording && state.page === "other") warnings.push(text("otherTree"));
  if (state.stopped) warnings.push(text(state.stopped.why === "refused" ? "refused" : "failing", state.stopped.status));
  else if (state.failed > 0) warnings.push(text("failed", state.failed));
  if (state.error) warnings.push(text("notSaved", state.error));
  element("warning").textContent = warnings.join(" ");
  const retry = state.stopped || state.failed > 0 ? [button("retry", "retry")] : [];
  element("buttons").replaceChildren(...buttonsFor(state), ...retry);
  element("note").textContent = state.recording ? text("howTo") : "";
};

document.documentElement.lang = browser.i18n.getUILanguage();
document.querySelector("h1").textContent = text("name");
const refresh = async () => show(await browser.runtime.sendMessage({ type: "state" }));
refresh();
setInterval(refresh, 500);
