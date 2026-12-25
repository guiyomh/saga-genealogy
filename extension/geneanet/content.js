// Between the page and the background: while recording, looks at the person shown and passes them on when they change.
(() => {
  const EVERY = 400;
  let timer = null;
  let last = null;

  document.addEventListener("saga-geneanet-answer", (event) => {
    if (timer === null || typeof event.detail !== "string" || event.detail === last) return;
    const page = JSON.parse(event.detail);
    if (page.loading) return;
    last = event.detail;
    browser.runtime.sendMessage({ type: "page", page });
  });

  const ask = () => document.dispatchEvent(new CustomEvent("saga-geneanet-ask"));

  const record = (on) => {
    if (on && timer === null) {
      last = null;
      timer = setInterval(ask, EVERY);
      ask();
    } else if (!on && timer !== null) {
      clearInterval(timer);
      timer = null;
    }
  };

  browser.storage.local.get("recording").then(({ recording }) => record(Boolean(recording)));
  browser.storage.onChanged.addListener((changes) => {
    if (changes.recording) record(Boolean(changes.recording.newValue));
  });

  // The image as the browser has it already, if the person opened it: no request leaves.
  browser.runtime.onMessage.addListener((message) => {
    if (message.type !== "cached") return undefined;
    // The page's own `fetch`, whose cache has what the page showed.
    return content.fetch(message.url, { cache: "only-if-cached", mode: "same-origin" })
      .then((answer) => (answer.ok ? answer.blob() : null))
      .catch(() => null);
  });
})();
