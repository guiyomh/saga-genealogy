// The hidden page that gives the file its address, for worker.js; it closes once the file no longer needs it.
let closing = null;

browser.runtime.onMessage.addListener((message) => {
  if (message.type !== "archive") return undefined;
  clearTimeout(closing);
  closing = setTimeout(() => window.close(), Archive.LASTS);
  return Archive.url().then((url) => ({ url }), (error) => ({ error: String(error) }));
});
