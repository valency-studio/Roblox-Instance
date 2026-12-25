/* Tooltip hitung mundur Anti AFK (jendela terpisah, selalu di atas) */

const { invoke } = window.__TAURI__.core;
const listen = window.__TAURI__.event ? window.__TAURI__.event.listen : null;

const I18N = {
  id: { "afk.tooltip": "Perawatan Anti-AFK dalam {n} detik" },
  en: { "afk.tooltip": "Anti-AFK Maintenance in {n}s" }
};

let lang = "id";
let lastRemaining = 0;
let pollTimer = 0;

function render(remaining) {
  const box = document.getElementById("afkTooltip");
  if (!box) return;
  const n = Math.max(0, parseInt(remaining, 10) || 0);
  if (n <= 0) {
    box.hidden = true;
    return;
  }
  const dict = I18N[lang] || I18N.en;
  box.textContent = dict["afk.tooltip"].replace("{n}", String(n));
  box.hidden = false;
}

async function refreshLang() {
  try {
    const settings = await invoke("get_settings");
    if (settings && (settings.lang === "id" || settings.lang === "en")) {
      lang = settings.lang;
    }
  } catch (e) {
    /* pakai bahasa sebelumnya */
  }
}

function update(remaining) {
  const n = Math.max(0, parseInt(remaining, 10) || 0);
  if (n > 0 && lastRemaining <= 0) {
    refreshLang().finally(() => render(n));
  } else {
    render(n);
  }
  lastRemaining = n;
}

async function poll() {
  try {
    update(Number(await invoke("poll_afk_tooltip")) || 0);
  } catch (e) {
    update(0);
  }
  // Saat hitung mundur aktif polling lebih rapat sebagai cadangan event.
  pollTimer = window.setTimeout(poll, lastRemaining > 0 ? 200 : 1000);
}

async function initTooltip() {
  await refreshLang();
  if (typeof listen === "function") {
    listen("afk-tooltip", (event) => {
      update(event.payload);
    }).catch(() => {
      /* polling tetap berjalan */
    });
  }
  poll();
}

window.addEventListener("DOMContentLoaded", initTooltip);
