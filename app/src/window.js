// Runs before the page on every screen. There is no system title bar: dragging, resizing and the window buttons are here.
(() => {
  const send = m => window.ipc.postMessage("window:" + m), root = () => document.documentElement;
  const mac = /^Mac/.test(navigator.platform);   // on macOS the buttons and edges are the system's
  window.CUZDONE_WINDOW = true;
  window.cuzdoneWindow = maximized => root().classList.toggle("maximized", maximized === "1");
  const setup = () => {
    root().classList.add("frameless"); if (mac) root().classList.add("mac");
    let box = document.getElementById("windowbuttons"), header = document.querySelector("body > header");
    if (!box) {   // lock, recovery and error screens
      const en = root().lang === "en", text = en ? ["Minimize", "Maximize", "Close"] : ["Küçült", "Büyüt", "Kapat"];
      const shapes = ["M5 12h14", "M6 6h12v12H6z", "M6 6l12 12M18 6 6 18"];
      header = document.createElement("div"); header.style.cssText = "position:fixed;inset:0 0 auto;height:56px;z-index:9";
      header.innerHTML = `<style>#windowbuttons[hidden]{display:none!important}#windowbuttons{position:absolute;top:10px;right:12px;display:flex;gap:2px}#windowbuttons button{display:grid;place-items:center;width:34px;height:34px;margin:0;padding:0;border:0;border-radius:9px;background:none;color:inherit;opacity:.7;cursor:pointer}#windowbuttons button:hover{opacity:1;background:color-mix(in srgb,currentColor 11%,transparent)}#windowbuttons button:last-child:hover{background:#d3382f;color:#fff}#windowbuttons svg{width:16px;height:16px}</style>
        <div id="windowbuttons">${["minimize", "maximize", "close"].map((m, i) => `<button type="button" data-p="${m}" title="${text[i]}" aria-label="${text[i]}"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="${shapes[i]}"/></svg></button>`).join("")}</div>`;
      document.body.append(header); box = document.getElementById("windowbuttons");
    }
    box.hidden = mac;
    for (const b of box.querySelectorAll("[data-p]")) b.onclick = () => send(b.dataset.p);
    // Drag by an empty spot, double click to maximize
    let head = null;
    header.addEventListener("mousedown", e => {
      if (e.button || e.target.closest("button, input, #panel, #lockmenu")) return;
      e.preventDefault(); document.activeElement?.blur();
      if (e.detail === 2) { head = null; send("maximize"); } else head = [e.clientX, e.clientY];
    });
    addEventListener("mousemove", e => {
      if (!head) return;
      if (!(e.buttons & 1)) { head = null; return; }
      if (Math.hypot(e.clientX - head[0], e.clientY - head[1]) > 3) { head = null; send("drag"); }
    });
    addEventListener("mouseup", () => { head = null; });
    if (mac) return;
    // Resize by dragging an edge
    const style = document.createElement("style");
    style.textContent = ".edge{position:fixed;z-index:100}.maximized .edge{display:none}"; document.head.append(style);
    const EDGES = { n: "inset:0 0 auto;height:4px", s: "inset:auto 0 0;height:4px", w: "inset:0 auto 0 0;width:4px", e: "inset:0 0 0 auto;width:4px",
      nw: "top:0;left:0;width:10px;height:10px", ne: "top:0;right:0;width:10px;height:10px", sw: "bottom:0;left:0;width:10px;height:10px", se: "bottom:0;right:0;width:10px;height:10px" };
    for (const y in EDGES) {
      const e = document.createElement("div"); e.className = "edge"; e.style.cssText = `${EDGES[y]};cursor:${y}-resize`;
      e.onmousedown = o => { if (!o.button) { o.preventDefault(); send(y); } };
      document.body.append(e);
    }
    send("state");
  };
  if (document.readyState === "loading") addEventListener("DOMContentLoaded", setup); else setup();
})();
