// Runs before the page: sets up a store that writes to data.json instead of localStorage.
(() => {
  /*LANGUAGE*/
  const data = /*DATA*/{};
  data.surum ??= 1;   // same as VERSION in storage.rs
  const { chat: chat, error: chatError } = /*CHAT*/{};
  window.CUZDONE_CHAT = chat;
  if (chatError) addEventListener("DOMContentLoaded", () => cuzdoneNotify(chatError, true));
  window.CUZDONE_APP = true;
  window.CUZDONE_TRANSLATE = translate;
  window.CUZDONE_LANG = d => { LANG = d; };
  window.CUZDONE_PASSWORD = /*PASSWORD*/{};   // { set, program }
  window.CUZDONE_BACKUPS = /*BACKUPS*/"";   // where the backups are
  window.CUZDONE_STORE = {
    getItem: k => !Object.hasOwn(data, k) ? null : typeof data[k] === "string" ? data[k] : JSON.stringify(data[k]),
    setItem(k, v) {
      try { data[k] = JSON.parse(v); } catch { data[k] = v; }
      window.ipc.postMessage("save:" + JSON.stringify(data, null, 1));
    },
  };
  window.CUZDONE_LOCK = () => { document.body.style.visibility = "hidden"; window.ipc.postMessage("lock:"); };
  // Banner at the top: a problem with saving or the backup. Empty text removes it.
  window.cuzdoneNotify = (m, isError) => {
    let e = document.getElementById("cuzdone-banner");
    if (!m) return e?.remove();
    if (!e) {
      e = document.createElement("div"); e.id = "cuzdone-banner"; e.setAttribute("role", "alert");
      document.body.prepend(e);
    }
    e.style.cssText = `position:sticky;top:0;z-index:99;padding:10px 20px;text-align:center;font:600 14px/1.4 system-ui;color:#fff;background:${isError ? "#b3261e" : "#8a5300"}`;
    e.textContent = translate(m);
  };
  window.cuzdoneClose = async m => {
    cuzdoneNotify(`Kaydedilemedi: ${m}`, true);
    document.getElementById("ask").close();
    const closeAnyway = await ask({ title: translate("Son değişiklikler kaydedilemedi"), body: translate(`${m}. Şimdi kapatırsan kaybolurlar.`), okText: translate("Yine de kapat"), danger: true });
    window.ipc.postMessage(closeAnyway ? "close" : "keepopen");
  };
  // Reload when index.html or added.json changes, but not while the user is typing
  let waiting = false;
  window.cuzdoneReload = () => {
    if (waiting) return;
    const a = document.activeElement, refresh = () => setTimeout(() => location.reload(), 50);
    if (!a?.matches("td input, #catname, #walletname, #passwordform input") && !document.querySelector("dialog[open]")) return refresh();
    waiting = true;
    document.addEventListener(document.querySelector("dialog[open]") ? "close" : "focusout", refresh, { prev: true, capture: true });
  };
  addEventListener("keydown", e => {
    if (e.key === "F5" || (e.ctrlKey && e.key.toLowerCase() === "r")) { e.preventDefault(); document.activeElement?.blur(); setTimeout(() => location.reload(), 50); }
  });
})();
