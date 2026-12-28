// The link with the Saga of this computer: the other side is crates/saga-net/src/browser.rs.
const Link = (() => {
  const PORT = 41791;
  const PROTOCOL = 1;

  const browserName = () => (typeof importScripts === "function" ? "Chrome" : "Firefox");

  // What Saga answers, with "status": "ok", "closed" (nobody answers), "unpaired", "noTree", "version", "code" or "failed".
  const post = async (path, body, key = "") => {
    let answer;
    try {
      answer = await fetch(`http://127.0.0.1:${PORT}${path}`, {
        method: "POST",
        headers: { Authorization: `Bearer ${key}` },
        body,
        credentials: "omit",
        cache: "no-store",
      });
    } catch {
      return { status: "closed" };
    }
    const status = { 200: "ok", 401: "unpaired", 403: "code", 409: "noTree", 426: "version" }[answer.status] ?? "failed";
    const said = await answer.json().catch(() => ({}));
    if (status === "ok" && said.protocol !== PROTOCOL) return { status: "version" };
    return { ...said, status };
  };

  const withKey = async (path, body) => {
    const { key } = await browser.storage.local.get("key");
    return key ? post(path, body, key) : { status: "unpaired" };
  };

  const pair = async (code) => {
    const answer = await post("/pair", JSON.stringify({ protocol: PROTOCOL, name: browserName(), code }));
    if (answer.status === "ok") await browser.storage.local.set({ key: answer.key });
    // The key is nobody's business, not even the popup's.
    return { status: answer.status };
  };

  return { pair, state: () => withKey("/state", ""), look: (file) => withKey("/look", file), send: (file) => withKey("/person", file) };
})();
