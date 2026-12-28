// In the pages of FamilySearch's Family Tree, before anything else runs there: keeps what the page receives of the person shown, asks nothing of the site. familysearch.js reads it.
(() => {
  // "https://www.familysearch.org/service/tree/tree-data/v8/person/AAAA-BBB/card": the version changes over time.
  const PARTS = [
    ["card", /\/tree-data\/\w+\/person\/([A-Z0-9]{4}-[A-Z0-9]{2,4})\/card(?:\?|$)/],
    ["portrait", /\/tps\/persons\/([A-Z0-9]{4}-[A-Z0-9]{2,4})\/portrait(?:\?|$)/],
    ["family", /\/tree-data\/\w+\/family-members\/person\/([A-Z0-9]{4}-[A-Z0-9]{2,4})(?:\?|$)/],
  ];
  const kept = new Map();

  const keep = (url, answer) => {
    for (const [part, address] of PARTS) {
      const id = address.exec(String(url))?.[1];
      if (!id) continue;
      Promise.resolve(answer())
        .then((data) => {
          if (data) kept.set(id, { ...kept.get(id), [part]: data });
        })
        // An answer that is not JSON: the page deals with it, there is nothing to keep.
        .catch(() => {});
    }
  };

  const { fetch, XMLHttpRequest } = window;
  window.fetch = async function (...asked) {
    const answer = await fetch.apply(this, asked);
    if (answer.ok) keep(answer.url, () => answer.clone().json());
    return answer;
  };
  const { send } = XMLHttpRequest.prototype;
  XMLHttpRequest.prototype.send = function (...body) {
    this.addEventListener("load", () => {
      if (this.status !== 200) return;
      keep(this.responseURL, () => (["", "text"].includes(this.responseType) ? JSON.parse(this.responseText) : this.responseType === "json" ? this.response : null));
    });
    return send.apply(this, body);
  };

  document.addEventListener("saga-geneanet-ask", () => {
    const id = /\/tree\/person\/(?:[^/]+\/)?([A-Z0-9]{4}-[A-Z0-9]{2,4})(?:\/|$)/.exec(location.pathname)?.[1];
    const { card, family, portrait } = kept.get(id) ?? {};
    const page = { site: "familysearch", id: id ?? null, card, family, portrait, loading: Boolean(id) && !(card && family) };
    document.dispatchEvent(new CustomEvent("saga-geneanet-answer", { detail: JSON.stringify(page) }));
  });
})();
