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

  // The page shown now, for the extension's window; after a click in the tree, the panel comes a moment later.
  const readNow = async () => {
    let page = null;
    for (let tries = 0; tries < 10; tries++) {
      const hear = (event) => (page = JSON.parse(event.detail));
      document.addEventListener("saga-geneanet-answer", hear, { once: true });
      ask();
      document.removeEventListener("saga-geneanet-answer", hear);
      if (page && !page.loading) return page;
      await new Promise((resolve) => setTimeout(resolve, 200));
    }
    // What Saga expects did not come: the page was open before the extension, or the site changed.
    return { unread: Boolean(page?.loading) };
  };
  browser.runtime.onMessage.addListener((message) => (message.type === "read" ? readNow() : undefined));

  // Chrome passes no blob in a message, only text.
  const dataUrl = (blob) => new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => resolve(reader.result);
    reader.onerror = () => reject(reader.error);
    reader.readAsDataURL(blob);
  });

  // The image as the browser has it already, if the person opened it: no request leaves.
  browser.runtime.onMessage.addListener((message) => {
    if (message.type !== "cached") return undefined;
    // Firefox gives the page's own `fetch`, whose cache has what the page showed, as `content.fetch`; in Chrome, `fetch` is the page's.
    const get = typeof content === "undefined" ? fetch : content.fetch;
    return get(message.url, { cache: "only-if-cached", mode: "same-origin" })
      .then((answer) => (answer.ok ? answer.blob() : null))
      .then((blob) => blob && dataUrl(blob))
      .catch(() => null);
  });
})();
