// The home page reads and downloads without this script. It follows a line of the wheel, and offers first the file for the visitor's computer.
{
  const wheel = document.querySelector(".roue");
  const caption = document.getElementById("qui");
  const title = `${caption.textContent} ${caption.dataset.aide}`;
  caption.textContent = title;
  const wedges = [...wheel.querySelectorAll("[data-n]")];

  const show = (wedge) => {
    // The child of the ancestor n is the person n / 2, down to 1, at the centre.
    const line = new Set();
    for (let n = Number(wedge.dataset.n); n; n >>= 1) line.add(n);
    wheel.classList.add("suit");
    for (const other of wedges) other.classList.toggle("la", line.has(Number(other.dataset.n)));
    caption.textContent = wedge.dataset.qui;
  };
  const follow = (event) => {
    const wedge = event.target.closest("[data-n]");
    if (wedge) show(wedge);
  };
  // On a phone the wheel is wider than the screen: it slides, from its middle.
  const frame = wheel.parentElement;
  frame.classList.add("glisse");
  frame.scrollLeft = (frame.scrollWidth - frame.clientWidth) / 2;
  // One ancestor at a time is in the order of the Tab key.
  const stop = (wedge) => {
    for (const other of wedges) {
      other.setAttribute("tabindex", other === wedge ? "0" : "-1");
      other.setAttribute("aria-selected", other === wedge);
    }
  };
  wheel.addEventListener("pointerover", follow);
  wheel.addEventListener("click", follow);
  // On the parent: Chromium makes an SVG element that listens to the focus a stop of its own.
  frame.addEventListener("focusin", (event) => {
    const wedge = event.target.closest("[data-n]");
    if (!wedge) return;
    stop(wedge);
    show(wedge);
  });

  // With the keyboard, the wheel is a list that one chooses from: up and down go to the father and the child, left and right to the persons beside.
  wheel.setAttribute("role", "listbox");
  for (const wedge of wedges) {
    wedge.setAttribute("role", "option");
    wedge.setAttribute("aria-label", wedge.dataset.qui);
  }
  stop(wedges[0]);
  wheel.addEventListener("keydown", (event) => {
    const wedge = event.target.closest("[data-n]");
    // With Alt, Ctrl or Command, the arrows belong to the browser: back, forward.
    if (!wedge || !event.key.startsWith("Arrow") || event.altKey || event.ctrlKey || event.metaKey) return;
    const n = Number(wedge.dataset.n);
    const place = wedges.indexOf(wedge);
    const next = { ArrowUp: wedges.find((w) => Number(w.dataset.n) >> 1 === n), ArrowDown: wedges.find((w) => Number(w.dataset.n) === n >> 1), ArrowLeft: wedges[place - 1], ArrowRight: wedges[place + 1] }[event.key];
    event.preventDefault();
    if (!next) return;
    next.focus({ preventScroll: true });
    const [seen, whole] = [next.getBoundingClientRect(), frame.getBoundingClientRect()];
    frame.scrollLeft += seen.left + seen.width / 2 - whole.left - whole.width / 2;
  });
  wheel.addEventListener("pointerleave", (event) => {
    if (event.pointerType !== "mouse") return;
    const chosen = wheel.querySelector("[data-n]:focus-visible");
    if (chosen) return show(chosen);
    wheel.classList.remove("suit");
    caption.textContent = title;
  });

  // A phone or a tablet cannot run Saga: it keeps the three files. An iPad says it is a Mac, but has a touch screen. The Linux package is for Intel and AMD processors only.
  const agent = navigator.userAgent;
  const phone = /iPhone|iPad|Android/.test(agent) || (/Mac/.test(agent) && navigator.maxTouchPoints > 1);
  const system = phone ? "" : /Windows/.test(agent) ? "win" : /Mac/.test(agent) ? "mac" : /Linux x86_64/.test(agent) ? "linux" : "";
  const card = system && document.querySelector(`[data-os="${system}"]`);
  const file = card && card.querySelector(".bouton");
  if (file) {
    card.classList.add("moi");
    const button = document.getElementById("dl");
    button.textContent = file.textContent;
    // A browser does not tell an Intel Mac, which Saga does not run on: the card says it before the download.
    if (system !== "mac") button.href = file.href;
  }
}
