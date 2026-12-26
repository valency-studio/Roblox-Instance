/* Roblox Multi Instance - frontend (tanpa bundler) */

const { invoke } = window.__TAURI__.core;

// ---------------------------------------------------------------------------
// Terjemahan
// ---------------------------------------------------------------------------

const I18N = {
  id: {
    "nav.home": "Beranda",
    "nav.afk": "Anti AFK",
    "nav.settings": "Pengaturan",
    "nav.about": "Tentang",
    "nav.collapse": "Ciutkan bilah sisi",
    "nav.expand": "Perluas bilah sisi",
    "tb.minimize": "Perkecil",
    "tb.pin": "Sematkan jendela",
    "tb.unpin": "Lepas sematan jendela",
    "tb.close": "Tutup",
    "side.title": "Multi-Instance",
    "side.instanceOne": "1 instance",
    "side.instances": "{n} instance",
    "common.hex": "HEX",
    "common.decrease": "Kurangi",
    "common.increase": "Tambah",
    "status.on": "Aktif",
    "status.off": "Nonaktif",
    "home.title": "Beranda",
    "home.subtitle": "Panel kontrol multi-instance Roblox.",
    "home.powerTitle": "Multi-Instance",
    "home.powerDesc": "Pegang penanda singleton Roblox atau tutup handle singleton tiap proses supaya kamu bisa membuka beberapa jendela game sekaligus.",
    "hero.onTitle": "Multi-Instance Aktif",
    "hero.offTitle": "Multi-Instance Nonaktif",
    "hero.onDescDefault": "Dua penanda singleton sedang dipegang aplikasi ini. Buka Roblox lagi untuk jendela kedua.",
    "hero.onDescH64": "Aplikasi sedang membersihkan handle singleton Roblox. Buka Roblox beberapa kali.",
    "hero.offDesc": "Aktifkan dulu, lalu buka Roblox lebih dari sekali.",
    "method.title": "Metode",
    "method.defaultDesc": "Memakai mutex Windows (ROBLOX_singletonMutex & ROBLOX_singletonEvent). Tidak perlu izin Administrator.",
    "method.handle64Desc": "Menutup handle singleton tiap proses Roblox lewat Handle64 dari Sysinternals. Perlu izin Administrator.",
    "method.locked": "Nonaktifkan dulu untuk mengganti metode.",
    "h64.found": "[handle64 ditemukan]",
    "h64.missing": "[handle64 belum ada]",
    "h64.untrusted": "[handle64 tidak tepercaya]",
    "h64.download": "Unduh Handle64",
    "h64.redownload": "Unduh ulang",
    "h64.downloaded": "Sudah diunduh",
    "h64.downloading": "Mengunduh…",
    "h64.adminOk": "Izin Administrator aktif.",
    "h64.adminNeeded": "Perlu izin Administrator. Jalankan ulang aplikasi sebagai Administrator.",
    "h64.downloadOk": "Handle64 berhasil diunduh.",
    "h64.downloadFail": "Gagal mengunduh Handle64: {e}",
    "err.admin": "Handle64 perlu izin Administrator. Jalankan ulang aplikasi sebagai Administrator.",
    "err.h64Missing": "handle64.exe belum ada. Unduh dulu lewat tombol Unduh Handle64.",
    "err.h64Untrusted": "handle64.exe tidak bertanda tangan Microsoft. Unduh ulang.",
    "btn.disable": "Nonaktifkan",
    "btn.enable": "Aktifkan Multi-Instance",
    "btn.open": "Buka Roblox",
    "proc.title": "Proses Roblox",
    "proc.refresh": "Segarkan",
    "proc.empty": "Tidak ada proses Roblox berjalan",
    "proc.emptyHint": "Buka Roblox Player untuk melihatnya di sini.",
    "proc.more": "+ {n} proses lainnya",
    "proc.showLess": "Tampilkan lebih sedikit",
    "proc.kill": "Tutup Semua Proses",
    "proc.confirm": "Klik lagi untuk konfirmasi",
    "toast.closingRoblox": "Menutup semua proses Roblox lalu mengaktifkan Multi-Instance…",
    "err.closeFailed": "Gagal menutup {n} proses Roblox. Tutup Roblox secara manual lalu coba lagi.",
    "proc.pid": "PID",
    "guide.title": "Cara Pakai",
    "guide.s1t": "Aktifkan multi-instance",
    "guide.s1d": "Klik Aktifkan Multi-Instance. Aplikasi memegang dua penanda singleton Roblox.",
    "guide.s1dH64": "Klik Aktifkan Multi-Instance. Aplikasi menutup handle singleton tiap proses Roblox.",
    "guide.s2t": "Buka Roblox",
    "guide.s2d": "Jalankan Roblox seperti biasa, lalu buka lagi untuk jendela kedua.",
    "guide.s3t": "Biarkan tetap terbuka",
    "guide.s3d": "Jangan tutup aplikasi ini selama kamu bermain.",
    "toast.enabledDefault": "Multi-instance (Default) aktif.",
    "toast.enabledH64": "Multi-instance (Handle64) aktif.",
    "toast.killedSome": "{n} proses Roblox ditutup.",
    "toast.disabled": "Multi-instance nonaktif. Roblox kembali ke satu jendela.",
    "toast.noProc": "Tidak ada proses Roblox yang berjalan.",
    "toast.killed": "{n} proses Roblox ditutup.",
    "toast.killFail": "{k} ditutup, {f} gagal ditutup.",
    "toast.enableFail": "Gagal mengaktifkan: {e}",
    "toast.saveFail": "Gagal menyimpan pengaturan.",
    "settings.title": "Pengaturan",
    "settings.subtitle": "Sesuaikan tampilan dan perilaku aplikasi.",
    "settings.appearance": "Tampilan",
    "settings.appearanceDesc": "Sesuaikan tema warna, warna aksen, dan bahasa tampilan.",
    "settings.theme": "Tema",
    "settings.themeDesc": "Pilih tampilan terang atau gelap.",
    "settings.themeLight": "Terang",
    "settings.themeDark": "Gelap",
    "settings.accent": "Warna Aksen",
    "settings.accentDesc": "Warna utama untuk tombol, ikon, dan sorotan.",
    "settings.language": "Bahasa",
    "settings.languageDesc": "Bahasa yang dipakai di seluruh aplikasi.",
    "settings.behavior": "Perilaku",
    "settings.behaviorDesc": "Atur cara aplikasi bekerja dengan Roblox.",
    "opt.auto": "Aktifkan otomatis saat aplikasi dibuka",
    "opt.autoDesc": "Aplikasi langsung memegang penanda singleton saat mulai.",
    "opt.confirmKill": "Minta konfirmasi sebelum menutup proses",
    "opt.confirmKillDesc": "Tombol tutup butuh klik kedua untuk konfirmasi.",
    "opt.forceClose": "Roblox ditutup otomatis saat mengaktifkan",
    "opt.forceCloseDesc": "Saat Multi-Instance diaktifkan, semua proses Roblox yang berjalan ditutup paksa dulu lalu aplikasi menunggu sampai semuanya berhenti, supaya tidak bentrok dengan penanda singleton milik Roblox.",
    "opt.forceCloseBadge": "Selalu",
    "opt.top": "Selalu di atas jendela lain",
    "opt.topDesc": "Jaga jendela ini tetap terlihat di atas jendela lain.",
    "about.title": "Tentang",
    "about.subtitle": "Apa aplikasi ini, dan bagaimana cara kerjanya.",
    "about.blurb": "Alat desktop kecil untuk membuka beberapa jendela Roblox di satu komputer. Ada dua metode: Default memegang penanda singleton Roblox, dan Handle64 menutup handle singleton tiap proses. Tidak ada file game yang diubah.",
    "about.licenseChip": "Gratis",
    "about.highlights": "Sorotan",
    "about.h1": "Dua metode multi-instance: Default (mutex) dan Handle64 (Sysinternals), jadi beberapa jendela game bisa terbuka bersamaan.",
    "about.h2": "Satu klik untuk mengaktifkan, menutup proses Roblox dengan rapi, dan membuka halaman Roblox.",
    "about.h3": "Hanya mengurus Roblox Player. Roblox Studio dan data game tidak disentuh.",
    "about.h4": "Gratis digunakan, tanpa akun, dan tanpa telemetri yang tidak kamu minta.",
    "about.details": "Detail",
    "about.version": "Versi",
    "about.platform": "Platform",
    "about.architecture": "Arsitektur",
    "about.runtime": "Runtime",
    "about.community": "Komunitas",
    "about.linkRoblox": "Roblox",
    "about.linkRobloxHint": "Buka halaman jelajah Roblox untuk mencari game.",
    "about.linkWeb": "Sumber ide awal",
    "about.linkWebHint": "Situs wearedevs.net, tempat aplikasi Multiple ROBLOX berasal.",
    "about.madeWith": "Dibuat dengan hati oleh {team}.",
    "update.section": "Pembaruan",
    "update.check": "Cek pembaruan",
    "update.checking": "Memeriksa…",
    "update.autoCheck": "Cek pembaruan otomatis",
    "update.autoCheckDesc": "Aplikasi mengecek versi terbaru saat dibuka. Kamu juga bisa cek manual kapan saja.",
    "update.title": "Update tersedia",
    "update.desc": "Versi baru tersedia. Baca catatan perubahan di bawah, lalu perbarui langsung dari aplikasi — tanpa membuka situs unduh.",
    "update.changelog": "Catatan perubahan",
    "update.later": "Nanti",
    "update.install": "Perbarui Sekarang",
    "update.downloading": "Mengunduh pembaruan…",
    "update.installing": "Pembaruan diunduh. Memasang… aplikasi akan tertutup sebentar.",
    "toast.upToDate": "Sudah memakai versi terbaru ({v}).",
    "toast.updateFail": "Gagal memeriksa pembaruan: {e}",
    "toast.downloadFail": "Gagal mengunduh update: {e}",
    "update.noInstaller": "Rilis terbaru tidak punya file yang bisa diunduh.",
    "update.changelogEmpty": "Tidak ada catatan perubahan.",
    "afk.title": "Anti AFK",
    "afk.pageSubtitle": "Atur input berkala untuk semua jendela Roblox. Tooltip hitung mundur 10 detik muncul di dekat kursor sebelum aksi dijalankan.",
    "afk.tooltip": "Perawatan Anti-AFK dalam {n} detik",
    "afk.desc": "Kirim tekanan tombol berkala ke semua jendela Roblox supaya tidak di-kick karena AFK.",
    "afk.enable": "Aktifkan Anti AFK",
    "afk.enableDesc": "Saat aktif, input dikirim ke tiap jendela Roblox sesuai interval.",
    "afk.key": "Tombol aksi",
    "afk.keyDesc": "Tombol yang ditekan saat Anti AFK berjalan. Klik lalu tekan tombol pilihanmu.",
    "afk.keyHint": "Tekan tombol atau klik mouse apa saja… (klik di luar untuk batal)",
    "afk.supported": "Didukung: tombol keyboard, F1–F12, tombol mouse, dan scroll.",
    "afk.pressCount": "Jumlah tekan",
    "afk.pressCountDesc": "Berapa kali tombol ditekan per jendela setiap interval.",
    "afk.interval": "Interval",
    "afk.intervalDesc": "Jeda antar aksi Anti AFK, dalam menit.",
    "afk.intervalUnit": "menit",
    "afk.trigger": "Trigger Sekarang",
    "afk.toastOn": "Anti AFK aktif.",
    "afk.toastOff": "Anti AFK nonaktif.",
    "afk.toastFail": "Gagal mengaktifkan Anti AFK: {e}",
    "afk.toastTriggered": "Aksi Anti AFK dikirim ke jendela Roblox.",
    "afk.toastNotRunning": "Anti AFK belum aktif.",
    "afk.infoOn": "Berjalan · tiap {m} menit · {key} × {n}",
    "afk.infoLast": "Terakhir: {time}",
    "afk.infoOff": "Nonaktif",
    "support.title": "Dukung Kami",
    "support.sub": "via Trakteer",
    "support.tip": "Buka halaman Trakteer untuk support/donasi",
    "support.aboutTitle": "Dukung pengembangan aplikasi",
    "support.aboutDesc": "Aplikasi ini gratis dan tanpa telemetri. Jika bermanfaat, dukung lewat Trakteer — bantuan kecilmu sangat berarti bagi proyek ini.",
    "support.cta": "Dukung via Trakteer"
  },
  en: {
    "nav.home": "Home",
    "nav.afk": "Anti AFK",
    "nav.settings": "Settings",
    "nav.about": "About",
    "nav.collapse": "Collapse sidebar",
    "nav.expand": "Expand sidebar",
    "tb.minimize": "Minimize",
    "tb.pin": "Pin window",
    "tb.unpin": "Unpin window",
    "tb.close": "Close",
    "side.title": "Multi-Instance",
    "side.instanceOne": "1 instance",
    "side.instances": "{n} instances",
    "common.hex": "HEX",
    "common.decrease": "Decrease",
    "common.increase": "Increase",
    "status.on": "Active",
    "status.off": "Inactive",
    "home.title": "Home",
    "home.subtitle": "Roblox multi-instance control panel.",
    "home.powerTitle": "Multi-Instance",
    "home.powerDesc": "Hold the Roblox singleton markers or close the singleton handle in each process so you can open several game windows at once.",
    "hero.onTitle": "Multi-Instance Active",
    "hero.offTitle": "Multi-Instance Inactive",
    "hero.onDescDefault": "This app holds both singleton markers. Open Roblox again for a second window.",
    "hero.onDescH64": "The app is clearing the Roblox singleton handles. Open Roblox several times.",
    "hero.offDesc": "Turn it on first, then open Roblox more than once.",
    "method.title": "Method",
    "method.defaultDesc": "Uses Windows mutexes (ROBLOX_singletonMutex & ROBLOX_singletonEvent). No Administrator rights needed.",
    "method.handle64Desc": "Closes the singleton handle in each Roblox process with Handle64 from Sysinternals. Needs Administrator rights.",
    "method.locked": "Turn it off first to change the method.",
    "h64.found": "[handle64 found]",
    "h64.missing": "[handle64 missing]",
    "h64.untrusted": "[handle64 not trusted]",
    "h64.download": "Download Handle64",
    "h64.redownload": "Download again",
    "h64.downloaded": "Downloaded",
    "h64.downloading": "Downloading…",
    "h64.adminOk": "Administrator rights active.",
    "h64.adminNeeded": "Needs Administrator rights. Run the app again as Administrator.",
    "h64.downloadOk": "Handle64 downloaded.",
    "h64.downloadFail": "Could not download Handle64: {e}",
    "err.admin": "Handle64 needs Administrator rights. Run the app again as Administrator.",
    "err.h64Missing": "handle64.exe is missing. Download it first with the Download Handle64 button.",
    "err.h64Untrusted": "handle64.exe is not signed by Microsoft. Download it again.",
    "btn.disable": "Turn Off",
    "btn.enable": "Turn On Multi-Instance",
    "btn.open": "Open Roblox",
    "proc.title": "Roblox Processes",
    "proc.refresh": "Refresh",
    "proc.empty": "No Roblox processes running",
    "proc.emptyHint": "Open Roblox Player to see them here.",
    "proc.more": "+ {n} more processes",
    "proc.showLess": "Show fewer",
    "proc.kill": "Close All Processes",
    "proc.confirm": "Click again to confirm",
    "toast.closingRoblox": "Closing all Roblox processes, then turning on Multi-Instance…",
    "err.closeFailed": "Could not close {n} Roblox process(es). Close Roblox manually and try again.",
    "proc.pid": "PID",
    "guide.title": "How to Use",
    "guide.s1t": "Turn on multi-instance",
    "guide.s1d": "Click Turn On Multi-Instance. The app holds both Roblox singleton markers.",
    "guide.s1dH64": "Click Turn On Multi-Instance. The app closes the singleton handle in each Roblox process.",
    "guide.s2t": "Open Roblox",
    "guide.s2d": "Start Roblox as usual, then open it again for a second window.",
    "guide.s3t": "Keep it open",
    "guide.s3d": "Do not close this app while you play.",
    "toast.enabledDefault": "Multi-instance (Default) is on.",
    "toast.enabledH64": "Multi-instance (Handle64) is on.",
    "toast.killedSome": "{n} Roblox processes closed.",
    "toast.disabled": "Multi-instance is off. Roblox is back to one window.",
    "toast.noProc": "No Roblox processes are running.",
    "toast.killed": "{n} Roblox processes closed.",
    "toast.killFail": "{k} closed, {f} failed to close.",
    "toast.enableFail": "Could not turn on: {e}",
    "toast.saveFail": "Could not save settings.",
    "settings.title": "Settings",
    "settings.subtitle": "Adjust the look and behavior of the app.",
    "settings.appearance": "Appearance",
    "settings.appearanceDesc": "Adjust the theme, accent color, and display language.",
    "settings.theme": "Theme",
    "settings.themeDesc": "Pick a light or dark look.",
    "settings.themeLight": "Light",
    "settings.themeDark": "Dark",
    "settings.accent": "Accent Color",
    "settings.accentDesc": "Main color for buttons, icons, and highlights.",
    "settings.language": "Language",
    "settings.languageDesc": "Language used across the whole app.",
    "settings.behavior": "Behavior",
    "settings.behaviorDesc": "Set how the app works with Roblox.",
    "opt.auto": "Turn on automatically at launch",
    "opt.autoDesc": "The app holds the singleton markers as soon as it starts.",
    "opt.confirmKill": "Ask before closing processes",
    "opt.confirmKillDesc": "The close button needs a second click to confirm.",
    "opt.forceClose": "Roblox is closed automatically when turning on",
    "opt.forceCloseDesc": "When Multi-Instance is turned on, all running Roblox processes are force-closed first and the app waits until they have fully exited, so they cannot conflict with Roblox's singleton markers.",
    "opt.forceCloseBadge": "Always",
    "opt.top": "Always on top of other windows",
    "opt.topDesc": "Keep this window visible above other windows.",
    "about.title": "About",
    "about.subtitle": "What this app is, and how it works.",
    "about.blurb": "A small desktop tool to open several Roblox windows on one computer. There are two methods: Default holds the Roblox singleton markers, and Handle64 closes the singleton handle in each process. No game files are changed.",
    "about.licenseChip": "Free",
    "about.highlights": "Highlights",
    "about.h1": "Two multi-instance methods: Default (mutex) and Handle64 (Sysinternals), so several game windows can stay open together.",
    "about.h2": "One click to turn on, close Roblox processes cleanly, and open the Roblox page.",
    "about.h3": "Only handles Roblox Player. Roblox Studio and game data are not touched.",
    "about.h4": "Free to use, with no accounts and no telemetry you did not ask for.",
    "about.details": "Details",
    "about.version": "Version",
    "about.platform": "Platform",
    "about.architecture": "Architecture",
    "about.runtime": "Runtime",
    "about.community": "Community",
    "about.linkRoblox": "Roblox",
    "about.linkRobloxHint": "Open the Roblox discover page to find games.",
    "about.linkWeb": "Original idea source",
    "about.linkWebHint": "wearedevs.net, where the Multiple ROBLOX app comes from.",
    "about.madeWith": "Made with care by {team}.",
    "update.section": "Updates",
    "update.check": "Check for updates",
    "update.checking": "Checking…",
    "update.autoCheck": "Automatic update checks",
    "update.autoCheckDesc": "The app checks for the latest version when it opens. You can also check manually anytime.",
    "update.title": "Update available",
    "update.desc": "A new version is available. Read the changelog below, then update right from the app — no download site needed.",
    "update.changelog": "Changelog",
    "update.later": "Later",
    "update.install": "Update now",
    "update.downloading": "Downloading update…",
    "update.installing": "Update downloaded. Installing… the app will close briefly.",
    "toast.upToDate": "You are on the latest version ({v}).",
    "toast.updateFail": "Update check failed: {e}",
    "toast.downloadFail": "Update download failed: {e}",
    "update.noInstaller": "The latest release has no downloadable file.",
    "update.changelogEmpty": "No changelog available.",
    "afk.title": "Anti AFK",
    "afk.pageSubtitle": "Configure periodic input for all Roblox windows. A 10-second countdown tooltip appears near the cursor before the action runs.",
    "afk.tooltip": "Anti-AFK Maintenance in {n}s",
    "afk.desc": "Send periodic key presses to every Roblox window so you are not kicked for being AFK.",
    "afk.enable": "Enable Anti AFK",
    "afk.enableDesc": "When on, input is sent to each Roblox window on the chosen interval.",
    "afk.key": "Action key",
    "afk.keyDesc": "The key pressed while Anti AFK runs. Click, then press the key you want.",
    "afk.keyHint": "Press any key or mouse button… (click outside to cancel)",
    "afk.supported": "Supported: keyboard keys, F1–F12, mouse buttons, and scroll.",
    "afk.pressCount": "Press count",
    "afk.pressCountDesc": "How many times the key is pressed per window on each interval.",
    "afk.interval": "Interval",
    "afk.intervalDesc": "Delay between Anti AFK actions, in minutes.",
    "afk.intervalUnit": "minutes",
    "afk.trigger": "Trigger Now",
    "afk.toastOn": "Anti AFK is on.",
    "afk.toastOff": "Anti AFK is off.",
    "afk.toastFail": "Could not turn on Anti AFK: {e}",
    "afk.toastTriggered": "Anti AFK action sent to Roblox windows.",
    "afk.toastNotRunning": "Anti AFK is not running.",
    "afk.infoOn": "Running · every {m} min · {key} × {n}",
    "afk.infoLast": "Last: {time}",
    "afk.infoOff": "Inactive",
    "support.title": "Support Us",
    "support.sub": "via Trakteer",
    "support.tip": "Open the Trakteer page to support/donate",
    "support.aboutTitle": "Support the development",
    "support.aboutDesc": "This app is free and telemetry-free. If it helps you, chip in via Trakteer — even a small tip means a lot for this project.",
    "support.cta": "Support on Trakteer"
  }
};

// ---------------------------------------------------------------------------
// State
// ---------------------------------------------------------------------------

const PRESETS = ["#10b981", "#3b82f6", "#8b5cf6", "#f43f5e", "#f59e0b", "#06b6d4"];
const TEAM = "Valency Studio";

const PAGE_META = {
  home: { icon: "#i-power", key: "nav.home" },
  afk: { icon: "#i-clock", key: "nav.afk" },
  settings: { icon: "#i-settings", key: "nav.settings" },
  about: { icon: "#i-info", key: "nav.about" }
};

const state = {
  page: "home",
  settings: {
    mode: "dark",
    accent: "#10b981",
    lang: "id",
    method: "default",
    autoEnable: false,
    confirmKill: true,
    alwaysOnTop: false,
    antiAfk: false,
    antiAfkKey: "w",
    antiAfkPressCount: 1,
    antiAfkInterval: 10
  },
  enabled: false,
  activeMethod: "",
  instances: 0,
  antiAfkRunning: false,
  afkLastRun: 0,
  afkRecording: false,
  afkIgnoreClick: false,
  afkBusy: false,
  startupPopover: "",
  openPopover: null,
  h64: { found: false, trusted: false, admin: false },
  h64Busy: false,
  processes: [],
  processesExpanded: false,
  processSignature: "",
  confirmArmed: false,
  confirmTimer: null,
  saveTimer: null,
  toastTimer: null,
  updateChecking: false,
  updateBusy: false,
  updateReturnFocus: null,
  about: { version: "", platform: "", arch: "", runtime: "" }
};

const $ = (sel) => document.querySelector(sel);
const $$ = (sel) => Array.from(document.querySelectorAll(sel));

function t(key, vars) {
  const lang = state.settings.lang === "en" ? "en" : "id";
  let text = (I18N[lang] && I18N[lang][key]) || key;
  if (vars) {
    for (const k of Object.keys(vars)) {
      text = text.replace("{" + k + "}", String(vars[k]));
    }
  }
  return text;
}

// ---------------------------------------------------------------------------
// Tema & aksen (logika sama dengan ThemeContext ValencyStudio)
// ---------------------------------------------------------------------------

const channelLuminance = (value) => {
  const srgb = value / 255;
  return srgb <= 0.04045 ? srgb / 12.92 : Math.pow((srgb + 0.055) / 1.055, 2.4);
};

function luminance(hex) {
  const match = /^#?([\da-f]{6})$/i.exec(String(hex).trim());
  if (!match) return 0;
  const body = match[1];
  const [r, g, b] = [0, 2, 4].map((offset) => parseInt(body.slice(offset, offset + 2), 16));
  return 0.2126 * channelLuminance(r) + 0.7152 * channelLuminance(g) + 0.0722 * channelLuminance(b);
}

function readableForegroundFor(accent) {
  return luminance(accent) > 0.45 ? "#0b0b0c" : "#ffffff";
}

function applyMode() {
  const dark = state.settings.mode !== "light";
  document.documentElement.classList.toggle("dark", dark);
  document.documentElement.classList.toggle("light", !dark);
  $$("#modeSeg button").forEach((b) => {
    const active = b.dataset.mode === (dark ? "dark" : "light");
    b.classList.toggle("active", active);
    b.setAttribute("aria-pressed", active ? "true" : "false");
  });
}

function applyAccent() {
  const accent = state.settings.accent;
  const root = document.documentElement;
  root.style.setProperty("--primary", accent);
  root.style.setProperty("--primary-foreground", readableForegroundFor(accent));
  const hexUpper = accent.toUpperCase();
  $("#accentHex").textContent = hexUpper;
  $("#accentBtn").style.background = accent;
  $("#accentPicker").value = accent;
  $("#accentInput").value = hexUpper;
}

function applyLanguage() {
  const lang = state.settings.lang === "en" ? "en" : "id";
  document.documentElement.lang = lang;
  $$("[data-i18n]").forEach((el) => {
    el.textContent = t(el.dataset.i18n);
  });
  $$("[data-i18n-title]").forEach((el) => {
    el.title = t(el.dataset.i18nTitle);
  });
  $$("[data-i18n-aria]").forEach((el) => {
    el.setAttribute("aria-label", t(el.dataset.i18nAria));
  });
  $("#langValue").textContent = lang === "en" ? "English" : "Bahasa Indonesia";
  $$("#langMenu button").forEach((b) => {
    const selected = b.dataset.lang === lang;
    b.classList.toggle("selected", selected);
    b.setAttribute("aria-selected", selected ? "true" : "false");
  });
  $("#aboutMade").textContent = t("about.madeWith", { team: TEAM });
  renderCollapseTitle();
  renderPageMeta();
  renderStatus();
  renderProcesses();
  renderSwitches();
  renderMethod();
  renderAfk();
}

function renderCollapseTitle() {
  const collapsed = $("#app").classList.contains("collapsed");
  const label = t(collapsed ? "nav.expand" : "nav.collapse");
  const btn = $("#collapseBtn");
  btn.title = label;
  btn.setAttribute("aria-label", label);
  $$(".nav-item").forEach((b) => {
    const meta = PAGE_META[b.dataset.page];
    if (collapsed && meta) {
      b.title = t(meta.key);
    } else {
      b.removeAttribute("title");
    }
  });
}

function showPage(page) {
  if (!PAGE_META[page]) page = "home";
  state.page = page;
  $$(".view").forEach((v) => v.classList.toggle("active", v.id === "page-" + page));
  $$(".nav-item").forEach((b) => {
    const active = b.dataset.page === page;
    b.classList.toggle("active", active);
    if (active) {
      b.setAttribute("aria-current", "page");
    } else {
      b.removeAttribute("aria-current");
    }
  });
  renderPageMeta();
}

function renderPageMeta() {
  const meta = PAGE_META[state.page] || PAGE_META.home;
  $("#tbIcon").setAttribute("href", meta.icon);
  $("#tbLabel").textContent = t(meta.key);
}

// ---------------------------------------------------------------------------
// Render
// ---------------------------------------------------------------------------

function renderStatus() {
  const on = state.enabled;
  const method = (on && state.activeMethod) || state.settings.method;
  $("#sideDot").classList.toggle("off", !on);
  const n = state.instances;
  $("#sideHeld").textContent = n === 1 ? t("side.instanceOne") : t("side.instances", { n });
  const pill = $("#statusPill");
  pill.classList.toggle("on", on);
  pill.classList.toggle("off", !on);
  $("#statusText").textContent = on ? t("status.on") : t("status.off");
  const powerCard = $("#powerCard");
  if (powerCard) powerCard.classList.toggle("is-active", on);
  $("#heroTitle").textContent = on ? t("hero.onTitle") : t("hero.offTitle");
  $("#heroDesc").textContent = on
    ? t(method === "handle64" ? "hero.onDescH64" : "hero.onDescDefault")
    : t("hero.offDesc");
  const btn = $("#toggleBtn");
  btn.classList.toggle("primary", !on);
  btn.classList.toggle("danger", on);
  $("#toggleLabel").textContent = on ? t("btn.disable") : t("btn.enable");
  renderMethod();
  renderPinButton();
}

function renderMethod() {
  const selected = state.settings.method === "handle64" ? "handle64" : "default";
  $$("#methodSeg button").forEach((b) => {
    const on = b.dataset.method === selected;
    b.classList.toggle("active", on);
    b.setAttribute("aria-checked", on ? "true" : "false");
  });
  const isH64 = selected === "handle64";
  $("#methodDesc").textContent = t(isH64 ? "method.handle64Desc" : "method.defaultDesc");
  $("#guideS1d").textContent = t(isH64 ? "guide.s1dH64" : "guide.s1d");
  $("#h64Box").hidden = !isH64;

  const info = state.h64;
  let stateText = t("h64.missing");
  let cls = "warn";
  if (info.found && info.trusted) {
    stateText = t("h64.found");
    cls = "ok";
  } else if (info.found) {
    stateText = t("h64.untrusted");
  }
  const stateEl = $("#h64State");
  stateEl.textContent = stateText;
  stateEl.className = "mono h64-state " + cls;

  const btn = $("#h64Download");
  const label = $("#h64BtnLabel");
  const icon = $("#h64Icon");
  const done = info.found && info.trusted && !state.h64Busy;
  btn.disabled = state.h64Busy || done;
  if (state.h64Busy) {
    label.textContent = t("h64.downloading");
    icon.setAttribute("href", "#i-download");
  } else if (done) {
    label.textContent = t("h64.downloaded");
    icon.setAttribute("href", "#i-check");
  } else {
    label.textContent = t(info.found ? "h64.redownload" : "h64.download");
    icon.setAttribute("href", "#i-download");
  }

  const adminEl = $("#h64Admin");
  adminEl.textContent = info.admin ? t("h64.adminOk") : t("h64.adminNeeded");
  adminEl.className = "h64-admin" + (info.admin ? "" : " warn");
}

function renderPinButton() {
  const pin = $("#pinBtn");
  const pinned = Boolean(state.settings.alwaysOnTop);
  pin.classList.toggle("active", pinned);
  pin.setAttribute("aria-pressed", pinned ? "true" : "false");
  pin.title = pinned ? t("tb.unpin") : t("tb.pin");
  pin.setAttribute("aria-label", pin.title);
}

function processKind(name) {
  const n = String(name || "").toLowerCase();
  if (n === "robloxplayerbeta.exe") return "live";
  if (n === "robloxcrashhandler.exe") return "warn";
  if (n === "robloxplayerlauncher.exe") return "info";
  return "muted";
}

function renderProcesses() {
  const list = $("#procList");
  const procs = state.processes;
  $("#procCount").textContent = String(procs.length);
  const limit = 5;
  const expanded = state.processesExpanded;
  const visible = expanded ? procs : procs.slice(0, limit);
  const signature =
    state.settings.lang +
    "|" +
    (expanded ? "all" : "top") +
    "|" +
    procs.map((p) => p.pid + ":" + p.name).join(",");
  if (signature === state.processSignature) return;
  state.processSignature = signature;
  list.innerHTML = "";
  if (procs.length === 0) {
    const empty = document.createElement("div");
    empty.className = "proc-empty";
    const icon = document.createElementNS("http://www.w3.org/2000/svg", "svg");
    icon.setAttribute("class", "ic");
    icon.setAttribute("aria-hidden", "true");
    const use = document.createElementNS("http://www.w3.org/2000/svg", "use");
    use.setAttribute("href", "#i-activity");
    icon.appendChild(use);
    const text = document.createElement("span");
    text.textContent = t("proc.empty");
    const small = document.createElement("small");
    small.textContent = t("proc.emptyHint");
    empty.append(icon, text, small);
    list.appendChild(empty);
    return;
  }
  visible.forEach((p) => {
    const row = document.createElement("div");
    row.className = "proc-item";
    const dot = document.createElement("span");
    dot.className = "pdot " + processKind(p.name);
    const name = document.createElement("span");
    name.className = "proc-name";
    name.textContent = p.name;
    const pid = document.createElement("span");
    pid.className = "proc-pid";
    pid.textContent = "PID " + p.pid;
    row.append(dot, name, pid);
    list.appendChild(row);
  });
  if (procs.length > limit) {
    const more = document.createElement("button");
    more.type = "button";
    more.className = "proc-more";
    more.setAttribute("aria-expanded", expanded ? "true" : "false");
    more.textContent = expanded
      ? t("proc.showLess")
      : t("proc.more", { n: procs.length - limit });
    more.addEventListener("click", () => {
      state.processesExpanded = !expanded;
      renderProcesses();
    });
    list.appendChild(more);
  }
}

function renderSwitches() {
  $$(".switch").forEach((sw) => {
    const key = sw.dataset.setting;
    const on = Boolean(state.settings[key]);
    sw.classList.toggle("on", on);
    sw.setAttribute("aria-checked", on ? "true" : "false");
  });
  renderPinButton();
}

const AFK_KEY_LABELS = {
  space: "Space",
  enter: "Enter",
  numpadenter: "Num Enter",
  tab: "Tab",
  backspace: "Backspace",
  shift: "Shift",
  ctrl: "Ctrl",
  alt: "Alt",
  capslock: "CapsLock",
  esc: "Esc",
  pgup: "PgUp",
  pgdown: "PgDown",
  end: "End",
  home: "Home",
  left: "←",
  up: "↑",
  right: "→",
  down: "↓",
  insert: "Insert",
  delete: "Delete",
  win: "Win",
  numlock: "NumLock",
  scrolllock: "ScrollLock",
  pause: "Pause",
  printscreen: "Print Screen",
  lmb: "LMB",
  rmb: "RMB",
  mmb: "MMB",
  mback: "Mouse Back",
  mfwd: "Mouse Forward",
  scroll_up: "Scroll ↑",
  scroll_down: "Scroll ↓"
};

function afkKeyLabel(key) {
  const k = String(key || "w").toLowerCase();
  return AFK_KEY_LABELS[k] || k.toUpperCase();
}

function renderAfk() {
  const running = Boolean(state.antiAfkRunning);
  const pill = $("#afkPill");
  pill.classList.toggle("on", running);
  pill.classList.toggle("off", !running);
  $("#afkStatusText").textContent = running ? t("status.on") : t("status.off");
  const keyBtn = $("#afkKeyBtn");
  if (!state.afkRecording) {
    keyBtn.textContent = afkKeyLabel(state.settings.antiAfkKey);
    $("#afkKeyHint").hidden = true;
    keyBtn.classList.remove("recording");
  }
  keyBtn.setAttribute("aria-busy", state.afkBusy ? "true" : "false");
  const pressInput = $("#afkPressCount");
  if (document.activeElement !== pressInput) {
    pressInput.value = String(state.settings.antiAfkPressCount);
  }
  const intervalInput = $("#afkInterval");
  if (document.activeElement !== intervalInput) {
    intervalInput.value = String(state.settings.antiAfkInterval);
  }
  $("#afkPressDown").disabled = state.afkBusy || state.settings.antiAfkPressCount <= 1;
  $("#afkPressUp").disabled = state.afkBusy || state.settings.antiAfkPressCount >= 10;
  $("#afkIntervalDown").disabled = state.afkBusy || state.settings.antiAfkInterval <= 1;
  $("#afkIntervalUp").disabled = state.afkBusy || state.settings.antiAfkInterval >= 120;
  $("#afkIntervalUnit").textContent = t("afk.intervalUnit");
  $("#afkTriggerBtn").disabled = !running;
  $("#afkSwitch").setAttribute("aria-busy", state.afkBusy ? "true" : "false");
  const info = $("#afkInfo");
  if (running) {
    let text = t("afk.infoOn", {
      m: state.settings.antiAfkInterval,
      key: afkKeyLabel(state.settings.antiAfkKey),
      n: state.settings.antiAfkPressCount
    });
    if (state.afkLastRun) {
      const time = new Date(state.afkLastRun * 1000).toLocaleTimeString([], {
        hour: "2-digit",
        minute: "2-digit",
        second: "2-digit"
      });
      text += " · " + t("afk.infoLast", { time });
    }
    info.textContent = text;
    info.classList.add("on");
  } else {
    info.textContent = t("afk.infoOff");
    info.classList.remove("on");
  }
}

function renderAbout() {
  const a = state.about;
  const version = a.version || "";
  $("#aboutVersionChip").textContent = version ? "v" + version : "—";
  $("#detailVersion").textContent = version || "—";
  $("#detailPlatform").textContent = a.platform || "—";
  $("#detailArch").textContent = a.arch || "—";
  $("#detailRuntime").textContent = a.runtime || "—";
  const sideVersion = $("#sideVersion");
  if (version) sideVersion.textContent = "v" + version;
}

function resetConfirmKill() {
  state.confirmArmed = false;
  if (state.confirmTimer) {
    clearTimeout(state.confirmTimer);
    state.confirmTimer = null;
  }
  const btn = $("#killBtn");
  btn.classList.remove("armed");
  $("#killLabel").textContent = t("proc.kill");
  $("#killHint").hidden = true;
}

function toast(text, kind, action) {
  const el = $("#toast");
  $("#toastText").textContent = text;
  el.className = "toast show" + (kind ? " " + kind : "");
  const act = $("#toastAction");
  if (action && action.label && typeof action.onClick === "function") {
    act.hidden = false;
    act.textContent = action.label;
    act.onclick = () => {
      el.classList.remove("show");
      act.onclick = null;
      action.onClick();
    };
  } else {
    act.hidden = true;
    act.onclick = null;
  }
  if (state.toastTimer) clearTimeout(state.toastTimer);
  state.toastTimer = setTimeout(() => {
    el.classList.remove("show");
  }, action ? 6000 : 4000);
}

// ---------------------------------------------------------------------------
// Aksi backend
// ---------------------------------------------------------------------------

function saveSettings() {
  if (state.saveTimer) clearTimeout(state.saveTimer);
  state.saveTimer = setTimeout(async () => {
    state.saveTimer = null;
    await flushSettings();
  }, 150);
}

async function flushSettings() {
  if (state.saveTimer) {
    clearTimeout(state.saveTimer);
    state.saveTimer = null;
  }
  try {
    await invoke("save_settings", { settings: state.settings });
  } catch (e) {
    toast(t("toast.saveFail"), "error");
  }
}

async function refresh(force) {
  if (!force && document.hidden) return;
  try {
    const [status, afk] = await Promise.all([
      invoke("get_status"),
      invoke("get_anti_afk_status").catch(() => null)
    ]);
    let procs = status && Array.isArray(status.processes) ? status.processes : null;
    if (!procs) {
      procs = await invoke("list_processes");
    }
    state.processes = procs || [];
    const on = Boolean(status && (status.active || status.held === 2));
    const method = (status && status.method) || "";
    const count = status && Number.isFinite(Number(status.instances))
      ? Number(status.instances)
      : state.processes.filter((p) => String(p.name).toLowerCase() === "robloxplayerbeta.exe").length;
    if (on !== state.enabled || method !== state.activeMethod || count !== state.instances) {
      state.enabled = on;
      state.activeMethod = method;
      state.instances = count;
      renderStatus();
    }
    const afkRunning = afk !== null && afk !== undefined
      ? Boolean(afk.running)
      : Boolean(status && status.antiAfkRunning);
    const afkLast = afk && afk.lastRun ? Number(afk.lastRun) : 0;
    if (afkRunning !== state.antiAfkRunning || afkLast !== state.afkLastRun) {
      state.antiAfkRunning = afkRunning;
      state.afkLastRun = afkLast;
      renderAfk();
    }
    renderProcesses();
  } catch (e) {
    /* biarkan data terakhir */
  }
}

async function refreshHandle64() {
  try {
    const info = await invoke("get_handle64_info");
    if (info) state.h64 = info;
  } catch (e) {
    /* abaikan */
  }
  renderMethod();
}

async function downloadHandle64() {
  if (state.h64Busy) return;
  state.h64Busy = true;
  renderMethod();
  try {
    const info = await invoke("download_handle64");
    if (info) state.h64 = info;
    state.h64Busy = false;
    toast(t("h64.downloadOk"), "success");
  } catch (e) {
    state.h64Busy = false;
    toast(t("h64.downloadFail", { e: String(e) }), "error");
  }
  renderMethod();
}

function setToggleBusy(busy) {
  const btn = $("#toggleBtn");
  btn.disabled = busy;
  btn.setAttribute("aria-busy", busy ? "true" : "false");
}

async function enableMulti() {
  const method = state.settings.method === "handle64" ? "handle64" : "default";
  setToggleBusy(true);
  // The backend force-closes every running Roblox process and waits for it
  // to exit before holding the singleton markers, so tell the user why.
  if (state.processes.length > 0) {
    toast(t("toast.closingRoblox"), "info");
  }
  try {
    const r = await invoke("enable_multi", { method });
    state.enabled = Boolean(r.active);
    state.activeMethod = r.method || "";
    if (Number.isFinite(Number(r.instances))) state.instances = Number(r.instances);
    renderStatus();
    let msg = t(r.method === "handle64" ? "toast.enabledH64" : "toast.enabledDefault");
    if (r.killed > 0) msg += " " + t("toast.killedSome", { n: r.killed });
    toast(msg, "success");
    refresh(true);
  } catch (e) {
    const raw = String(e);
    let msg;
    if (raw.includes("admin_required")) msg = t("err.admin");
    else if (raw.includes("handle64_missing")) msg = t("err.h64Missing");
    else if (raw.includes("handle64_untrusted")) msg = t("err.h64Untrusted");
    else if (raw.includes("roblox_close_failed:")) {
      const n = parseInt(raw.split("roblox_close_failed:")[1], 10) || 0;
      msg = t("err.closeFailed", { n });
    } else msg = t("toast.enableFail", { e: raw });
    toast(msg, "error");
    refresh(true);
  } finally {
    setToggleBusy(false);
  }
}

async function disableMulti() {
  setToggleBusy(true);
  try {
    await invoke("disable_multi");
    state.enabled = false;
    state.activeMethod = "";
    renderStatus();
    toast(t("toast.disabled"), "warn");
    refresh(true);
  } catch (e) {
    toast(t("toast.enableFail", { e: String(e) }), "error");
  } finally {
    setToggleBusy(false);
  }
}

function toggleMulti() {
  if (state.enabled) {
    disableMulti();
    return;
  }
  enableMulti();
}

async function startAntiAfk(silent) {
  const key = String(state.settings.antiAfkKey || "w").toLowerCase();
  const pressCount = Math.min(10, Math.max(1, parseInt(state.settings.antiAfkPressCount, 10) || 1));
  const interval = Math.min(120, Math.max(1, parseInt(state.settings.antiAfkInterval, 10) || 10));
  try {
    const status = await invoke("start_anti_afk", { key, pressCount, interval });
    state.antiAfkRunning = Boolean(status && status.running);
    state.afkLastRun = status && status.lastRun ? Number(status.lastRun) : 0;
    renderAfk();
    if (!silent) toast(t("afk.toastOn"), "success");
    return true;
  } catch (e) {
    state.antiAfkRunning = false;
    renderAfk();
    if (!silent) toast(t("afk.toastFail", { e: String(e) }), "error");
    return false;
  }
}

async function stopAntiAfk(silent) {
  try {
    const status = await invoke("stop_anti_afk");
    state.antiAfkRunning = Boolean(status && status.running);
    state.afkLastRun = status && status.lastRun ? Number(status.lastRun) : 0;
  } catch (e) {
    state.antiAfkRunning = false;
  }
  renderAfk();
  if (!silent) toast(t("afk.toastOff"), "info");
}

async function triggerAntiAfk() {
  try {
    const ok = await invoke("trigger_anti_afk");
    toast(t(ok ? "afk.toastTriggered" : "afk.toastNotRunning"), ok ? "success" : "warn");
  } catch (e) {
    toast(String(e), "error");
  }
}

async function toggleAntiAfk() {
  if (state.afkBusy) return;
  state.afkBusy = true;
  renderAfk();
  try {
    if (state.settings.antiAfk) {
      state.settings.antiAfk = false;
      renderSwitches();
      await stopAntiAfk(false);
    } else {
      const ok = await startAntiAfk(false);
      state.settings.antiAfk = ok;
      renderSwitches();
    }
  } finally {
    state.afkBusy = false;
    renderAfk();
  }
  saveSettings();
}

function setAfkKey(token) {
  state.settings.antiAfkKey = String(token).toLowerCase();
  renderAfk();
  saveSettings();
  if (state.antiAfkRunning) startAntiAfk(true);
}

async function commitAfkNumber(which, rawValue) {
  const isPress = which === "pressCount";
  const min = 1;
  const max = isPress ? 10 : 120;
  const input = isPress ? $("#afkPressCount") : $("#afkInterval");
  const fallback = isPress ? state.settings.antiAfkPressCount : state.settings.antiAfkInterval;
  const raw = parseInt(rawValue, 10);
  const val = Number.isFinite(raw) ? Math.min(max, Math.max(min, raw)) : fallback;
  if (isPress) {
    state.settings.antiAfkPressCount = val;
  } else {
    state.settings.antiAfkInterval = val;
  }
  // renderAfk() skips the focused input, so force the clamped value here.
  input.value = String(val);
  renderAfk();
  saveSettings();
  if (state.antiAfkRunning) await startAntiAfk(true);
}

function adjustAfkNumber(which, delta) {
  const current = which === "pressCount"
    ? state.settings.antiAfkPressCount
    : state.settings.antiAfkInterval;
  const next = Math.min(
    which === "pressCount" ? 10 : 120,
    Math.max(1, Number(current) + delta)
  );
  return commitAfkNumber(which, next);
}

function afkTokenFromKeyEvent(e) {
  const key = e.key;
  if (!key) return null;
  if (key === " ") return "space";
  if (e.code === "NumpadEnter") return "numpadenter";
  const named = {
    Enter: "enter",
    Tab: "tab",
    Backspace: "backspace",
    Escape: "esc",
    Shift: "shift",
    Control: "ctrl",
    Alt: "alt",
    CapsLock: "capslock",
    PageUp: "pgup",
    PageDown: "pgdown",
    End: "end",
    Home: "home",
    Insert: "insert",
    Delete: "delete",
    ArrowLeft: "left",
    ArrowUp: "up",
    ArrowRight: "right",
    ArrowDown: "down",
    Pause: "pause",
    PrintScreen: "printscreen"
  };
  if (named[key]) return named[key];
  if (/^[fF]([1-9]|1[0-2])$/.test(key)) return key.toLowerCase();
  if (key.length === 1 && /[\x21-\x7e]/.test(key)) return key.toLowerCase();
  return null;
}

function startAfkRecording() {
  if (state.afkRecording) return;
  state.afkRecording = true;
  const btn = $("#afkKeyBtn");
  btn.classList.add("recording");
  btn.textContent = "…";
  $("#afkKeyHint").hidden = false;
}

function finishAfkRecording(token) {
  state.afkRecording = false;
  state.afkIgnoreClick = true;
  setTimeout(() => {
    state.afkIgnoreClick = false;
  }, 60);
  $("#afkKeyBtn").classList.remove("recording");
  $("#afkKeyHint").hidden = true;
  if (token) setAfkKey(token);
  else renderAfk();
}

function cancelAfkRecording() {
  state.afkRecording = false;
  renderAfk();
}

async function killAllProcesses() {
  const btn = $("#killBtn");
  if (state.settings.confirmKill && !state.confirmArmed) {
    state.confirmArmed = true;
    btn.classList.add("armed");
    $("#killLabel").textContent = t("proc.confirm");
    $("#killHint").hidden = false;
    state.confirmTimer = setTimeout(resetConfirmKill, 4000);
    return;
  }
  resetConfirmKill();
  try {
    const r = await invoke("kill_all");
    state.processes = [];
    renderProcesses();
    if (r.killed === 0 && r.failed === 0) {
      toast(t("toast.noProc"), "info");
    } else if (r.failed > 0) {
      toast(t("toast.killFail", { k: r.killed, f: r.failed }), "warn");
    } else {
      toast(t("toast.killed", { n: r.killed }), "success");
    }
    refresh();
  } catch (e) {
    toast(String(e), "error");
  }
}

async function openUrl(url) {
  try {
    await invoke("open_url", { url });
  } catch (e) {
    /* abaikan */
  }
}

async function windowAction(action) {
  try {
    await invoke("window_action", { action });
  } catch (e) {
    /* abaikan */
  }
}

async function setAlwaysOnTop(on) {
  try {
    await invoke("set_always_on_top", { on });
  } catch (e) {
    /* abaikan */
  }
}

// ---------------------------------------------------------------------------
// Pengaturan: aksen, tema, bahasa, popover
// ---------------------------------------------------------------------------

function setMode(mode) {
  state.settings.mode = mode === "light" ? "light" : "dark";
  applyMode();
  saveSettings();
}

function setAccent(hex) {
  const clean = String(hex).trim().toLowerCase();
  if (!/^#[0-9a-f]{6}$/.test(clean)) return;
  state.settings.accent = clean;
  applyAccent();
  saveSettings();
}

function setLanguage(lang) {
  state.settings.lang = lang === "en" ? "en" : "id";
  applyLanguage();
  saveSettings();
}

function closePopovers() {
  $("#accentPopover").hidden = true;
  $("#langMenu").hidden = true;
  $("#accentBtn").setAttribute("aria-expanded", "false");
  $("#langBtn").setAttribute("aria-expanded", "false");
  state.openPopover = null;
}

function placePopover(pop, anchor) {
  state.openPopover = { pop, anchor };
  pop.hidden = false;
  const r = anchor.getBoundingClientRect();
  const pw = pop.offsetWidth;
  const ph = pop.offsetHeight;
  let left = r.right - pw;
  left = Math.max(8, Math.min(left, window.innerWidth - pw - 8));
  let top = r.bottom + 8;
  if (top + ph > window.innerHeight - 8) {
    top = Math.max(8, r.top - ph - 8);
  }
  pop.style.left = Math.round(left) + "px";
  pop.style.top = Math.round(top) + "px";
}

function buildPresets() {
  const wrap = $("#accentPresets");
  wrap.innerHTML = "";
  PRESETS.forEach((hex) => {
    const b = document.createElement("button");
    b.type = "button";
    b.style.background = hex;
    b.title = hex.toUpperCase();
    b.addEventListener("click", (e) => {
      e.stopPropagation();
      setAccent(hex);
    });
    wrap.appendChild(b);
  });
}

// ---------------------------------------------------------------------------
// Update (GitHub Releases)
// ---------------------------------------------------------------------------

function escapeHtml(s) {
  return String(s)
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;")
    .replace(/'/g, "&#39;");
}

// Markdown ringan untuk changelog release GitHub (input sudah di-escape).
function renderChangelogLight(src) {
  const text = String(src || "").trim();
  if (!text) return "";
  return escapeHtml(text)
    .replace(/^###### (.*)$/gm, "<h6>$1</h6>")
    .replace(/^##### (.*)$/gm, "<h6>$1</h6>")
    .replace(/^#### (.*)$/gm, "<h5>$1</h5>")
    .replace(/^### (.*)$/gm, "<h5>$1</h5>")
    .replace(/^## (.*)$/gm, "<h4>$1</h4>")
    .replace(/^# (.*)$/gm, "<h4>$1</h4>")
    .replace(/\*\*(.+?)\*\*/g, "<strong>$1</strong>")
    .replace(/`([^`]+)`/g, "$1")
    .replace(/\[(.+?)\]\((https?:\/\/[^\s)]+)\)/g, "$1")
    .replace(/^[-*] (.*)$/gm, "<li>$1</li>")
    .split(/\n{2,}/)
    .map((block) =>
      /^<h\d>|^<li>/.test(block.trim()) ? block : "<p>" + block.replace(/\n/g, "<br>") + "</p>"
    )
    .join("");
}

function showUpdateModal(info) {
  $("#updateCurrent").textContent = "v" + info.current;
  $("#updateLatest").textContent = "v" + info.latest;
  const changelog = $("#updateChangelog");
  const html = renderChangelogLight(info.changelog);
  changelog.innerHTML = html || "<p>" + escapeHtml(t("update.changelogEmpty")) + "</p>";
  const status = $("#updateStatus");
  status.hidden = true;
  status.textContent = "";
  status.classList.remove("busy");
  const install = $("#updateInstall");
  const later = $("#updateLater");
  const close = $("#updateClose");
  install.disabled = false;
  install.textContent = t("update.install");
  later.disabled = false;
  if (close) close.disabled = false;
  state.updateReturnFocus = document.activeElement instanceof HTMLElement
    ? document.activeElement
    : null;
  $("#updateModal").hidden = false;
  document.body.classList.add("modal-open");
  requestAnimationFrame(() => install.focus());
}

function closeUpdateModal() {
  if (state.updateBusy) return;
  const modal = $("#updateModal");
  if (modal.hidden) return;
  modal.hidden = true;
  document.body.classList.remove("modal-open");
  const prev = state.updateReturnFocus;
  state.updateReturnFocus = null;
  if (prev && prev.isConnected && typeof prev.focus === "function") {
    prev.focus();
  }
}

async function checkUpdate(manual) {
  if (state.updateChecking) return;
  state.updateChecking = true;
  const btn = $("#checkUpdateBtn");
  if (btn) {
    btn.disabled = true;
    btn.setAttribute("aria-busy", "true");
    btn.textContent = t("update.checking");
  }
  let info;
  try {
    info = await invoke("check_update");
  } catch (e) {
    if (manual) toast(t("toast.updateFail", { e: String(e) }), "error");
    return;
  } finally {
    state.updateChecking = false;
    if (btn) {
      btn.disabled = false;
      btn.removeAttribute("aria-busy");
      btn.textContent = t("update.check");
    }
  }
  state.update = info;
  if (!info || !info.available) {
    if (manual) toast(t("toast.upToDate", { v: info ? info.current : "—" }), "success");
    return;
  }
  if (!info.downloadUrl) {
    if (manual) toast(t("update.noInstaller"), "warn");
    return;
  }
  showUpdateModal(info);
}

async function doUpdate() {
  const info = state.update;
  if (!info || !info.downloadUrl || state.updateBusy) return;
  const status = $("#updateStatus");
  const install = $("#updateInstall");
  const later = $("#updateLater");
  const close = $("#updateClose");
  state.updateBusy = true;
  install.disabled = true;
  later.disabled = true;
  if (close) close.disabled = true;
  status.hidden = false;
  status.classList.add("busy");
  status.textContent = t("update.downloading");
  try {
    await invoke("download_update", { url: info.downloadUrl });
    status.textContent = t("update.installing");
    await invoke("install_update");
    // Aplikasi ditutup; installer mengambil alih.
  } catch (e) {
    state.updateBusy = false;
    status.hidden = true;
    status.textContent = "";
    status.classList.remove("busy");
    install.disabled = false;
    later.disabled = false;
    if (close) close.disabled = false;
    toast(t("toast.downloadFail", { e: String(e) }), "error");
  }
}

// ---------------------------------------------------------------------------
// Event
// ---------------------------------------------------------------------------

function bindEvents() {
  // Navigasi
  $$(".nav-item").forEach((b) => {
    b.addEventListener("click", () => showPage(b.dataset.page));
  });

  // Sidebar ciut / luas
  const app = $("#app");
  $("#collapseBtn").addEventListener("click", () => {
    app.classList.add("collapsed");
    renderCollapseTitle();
  });
  $("#sideBrand").addEventListener("click", () => {
    if (app.classList.contains("collapsed")) {
      app.classList.remove("collapsed");
      renderCollapseTitle();
    }
  });

  // Titlebar: geser, kecilkan, sematkan, tutup
  $("#titlebar").addEventListener("mousedown", (e) => {
    if (e.button === 0 && !e.target.closest("button")) {
      windowAction("drag");
    }
  });
  $("#minBtn").addEventListener("click", () => windowAction("minimize"));
  $("#closeBtn").addEventListener("click", async () => {
    await flushSettings();
    windowAction("close");
  });
  $("#pinBtn").addEventListener("click", async () => {
    state.settings.alwaysOnTop = !state.settings.alwaysOnTop;
    renderSwitches();
    saveSettings();
    await setAlwaysOnTop(state.settings.alwaysOnTop);
  });

  // Beranda
  $("#toggleBtn").addEventListener("click", toggleMulti);
  $("#openBtn").addEventListener("click", () => openUrl("https://www.roblox.com/discover"));
  $("#refreshBtn").addEventListener("click", () => refresh(true));
  $("#killBtn").addEventListener("click", killAllProcesses);

  // Pengaturan
  $$("#modeSeg button").forEach((b) => {
    b.addEventListener("click", () => setMode(b.dataset.mode));
  });

  const accentBtn = $("#accentBtn");
  const accentPop = $("#accentPopover");
  accentBtn.addEventListener("click", (e) => {
    e.stopPropagation();
    const open = accentPop.hidden;
    closePopovers();
    if (open) {
      placePopover(accentPop, accentBtn);
      accentBtn.setAttribute("aria-expanded", "true");
    }
  });
  accentPop.addEventListener("click", (e) => e.stopPropagation());

  $("#accentPicker").addEventListener("input", (e) => setAccent(e.target.value));
  $("#accentInput").addEventListener("input", (e) => {
    const v = e.target.value.trim();
    if (/^#[0-9a-fA-F]{6}$/.test(v)) setAccent(v);
  });

  const langBtn = $("#langBtn");
  const langMenu = $("#langMenu");
  langBtn.addEventListener("click", (e) => {
    e.stopPropagation();
    const open = langMenu.hidden;
    closePopovers();
    if (open) {
      placePopover(langMenu, langBtn);
      langBtn.setAttribute("aria-expanded", "true");
    }
  });
  langMenu.addEventListener("click", (e) => e.stopPropagation());
  $$("#langMenu button").forEach((b) => {
    b.addEventListener("click", () => {
      setLanguage(b.dataset.lang);
      closePopovers();
    });
  });

  document.addEventListener("click", closePopovers);
  document.addEventListener("keydown", (e) => {
    if (e.key !== "Escape") return;
    const modal = $("#updateModal");
    if (modal && !modal.hidden) {
      e.preventDefault();
      closeUpdateModal();
      return;
    }
    if (state.afkRecording) return;
    closePopovers();
    resetConfirmKill();
  });
  $$(".view-body").forEach((el) =>
    el.addEventListener("scroll", closePopovers, { passive: true })
  );
  window.addEventListener("resize", () => {
    if (state.openPopover) {
      placePopover(state.openPopover.pop, state.openPopover.anchor);
    }
  });

  // Metode multi-instance
  $$("#methodSeg button").forEach((b) => {
    b.addEventListener("click", () => {
      if (state.enabled) {
        toast(t("method.locked"), "warn");
        return;
      }
      const next = b.dataset.method === "handle64" ? "handle64" : "default";
      if (next === state.settings.method) return;
      state.settings.method = next;
      saveSettings();
      renderMethod();
      if (next === "handle64") refreshHandle64();
    });
  });
  $("#h64Download").addEventListener("click", downloadHandle64);

  // Switch perilaku
  $$(".switch").forEach((sw) => {
    sw.addEventListener("click", async () => {
      const key = sw.dataset.setting;
      if (key === "antiAfk") {
        toggleAntiAfk();
        return;
      }
      state.settings[key] = !state.settings[key];
      renderSwitches();
      saveSettings();
      if (key === "alwaysOnTop") {
        await setAlwaysOnTop(state.settings.alwaysOnTop);
      }
    });
  });

  // Anti AFK
  const afkKeyBtn = $("#afkKeyBtn");
  afkKeyBtn.addEventListener("click", () => {
    if (state.afkIgnoreClick) {
      state.afkIgnoreClick = false;
      return;
    }
    if (state.afkRecording) return;
    startAfkRecording();
  });
  afkKeyBtn.addEventListener("contextmenu", (e) => {
    e.preventDefault();
  });
  document.addEventListener(
    "wheel",
    (e) => {
      if (!state.afkRecording) return;
      e.preventDefault();
      e.stopPropagation();
      finishAfkRecording(e.deltaY < 0 ? "scroll_up" : "scroll_down");
    },
    { passive: false, capture: true }
  );
  document.addEventListener(
    "keydown",
    (e) => {
      if (!state.afkRecording) return;
      e.preventDefault();
      e.stopPropagation();
      const token = afkTokenFromKeyEvent(e);
      if (token) finishAfkRecording(token);
    },
    true
  );
  document.addEventListener(
    "mousedown",
    (e) => {
      if (!state.afkRecording) return;
      if (e.target !== afkKeyBtn) {
        cancelAfkRecording();
        return;
      }
      e.preventDefault();
      e.stopPropagation();
      const map = { 0: "lmb", 1: "mmb", 2: "rmb", 3: "mback", 4: "mfwd" };
      if (map[e.button]) finishAfkRecording(map[e.button]);
    },
    true
  );
  $("#afkTriggerBtn").addEventListener("click", triggerAntiAfk);
  $("#afkPressCount").addEventListener("change", (e) => commitAfkNumber("pressCount", e.target.value));
  $("#afkInterval").addEventListener("change", (e) => commitAfkNumber("interval", e.target.value));
  $("#afkPressDown").addEventListener("click", () => adjustAfkNumber("pressCount", -1));
  $("#afkPressUp").addEventListener("click", () => adjustAfkNumber("pressCount", 1));
  $("#afkIntervalDown").addEventListener("click", () => adjustAfkNumber("interval", -1));
  $("#afkIntervalUp").addEventListener("click", () => adjustAfkNumber("interval", 1));

  // Tautan di halaman Tentang
  $$("[data-url]").forEach((b) => {
    b.addEventListener("click", () => openUrl(b.dataset.url));
  });

  // Update
  $("#checkUpdateBtn").addEventListener("click", () => checkUpdate(true));
  $("#updateInstall").addEventListener("click", doUpdate);
  $("#updateLater").addEventListener("click", closeUpdateModal);
  $("#updateClose").addEventListener("click", closeUpdateModal);
  $("#updateModal").addEventListener("mousedown", (e) => {
    if (e.target === $("#updateModal")) closeUpdateModal();
  });
  $("#updateModal").addEventListener("keydown", (e) => {
    if (e.key !== "Tab") return;
    const focusables = $$(
      '#updateModal button:not([disabled]), #updateModal [href], #updateModal input:not([disabled]), #updateModal [tabindex]:not([tabindex="-1"])'
    );
    if (!focusables.length) return;
    const first = focusables[0];
    const last = focusables[focusables.length - 1];
    if (e.shiftKey && document.activeElement === first) {
      e.preventDefault();
      last.focus();
    } else if (!e.shiftKey && document.activeElement === last) {
      e.preventDefault();
      first.focus();
    }
  });
}

// ---------------------------------------------------------------------------
// Mulai
// ---------------------------------------------------------------------------

async function init() {
  try {
    const loaded = await invoke("get_settings");
    if (loaded) Object.assign(state.settings, loaded);
  } catch (e) {
    /* pakai bawaan */
  }
  try {
    const startup = await invoke("get_startup");
    if (startup) {
      if (startup.lang && (startup.lang === "id" || startup.lang === "en")) {
        state.settings.lang = startup.lang;
      }
      if (startup.mode && (startup.mode === "dark" || startup.mode === "light")) {
        state.settings.mode = startup.mode;
      }
      if (startup.accent && /^#[0-9a-f]{6}$/i.test(startup.accent)) {
        state.settings.accent = startup.accent.toLowerCase();
      }
      if (startup.page && PAGE_META[startup.page]) {
        state.page = startup.page;
      }
      if (startup.popover === "accent" || startup.popover === "lang") {
        state.startupPopover = startup.popover;
      }
    }
  } catch (e) {
    /* abaikan */
  }

  buildPresets();
  bindEvents();
  applyMode();
  applyAccent();
  applyLanguage();
  renderSwitches();
  renderAfk();
  renderAbout();
  resetConfirmKill();
  showPage(state.page);
  if (state.startupPopover === "accent") {
    showPage("settings");
    placePopover($("#accentPopover"), $("#accentBtn"));
  } else if (state.startupPopover === "lang") {
    showPage("settings");
    placePopover($("#langMenu"), $("#langBtn"));
  }

  // Info aplikasi untuk halaman Tentang
  (async () => {
    try {
      const version = await invoke("get_app_version");
      if (version) state.about.version = String(version);
    } catch (e) {
      /* tetap tampil sebagai tanda hubung */
    }
    try {
      const info = await invoke("get_runtime_info");
      if (info) {
        state.about.platform = info.platform || "";
        state.about.arch = info.arch || "";
        state.about.runtime = info.runtime || "";
      }
    } catch (e) {
      /* sebagian info tetap tampil */
    }
    renderAbout();
  })();

  try {
    const status = await invoke("get_status");
    state.enabled = Boolean(status && (status.active || status.held === 2));
    state.activeMethod = (status && status.method) || "";
    if (status && Number.isFinite(Number(status.instances))) state.instances = Number(status.instances);
  } catch (e) {
    /* abaikan */
  }
  renderStatus();
  refreshHandle64();

  if (state.settings.alwaysOnTop) {
    setAlwaysOnTop(true);
  }

  await refresh(true);
  setInterval(() => refresh(false), 2000);
  window.addEventListener("focus", () => refresh(true));
  document.addEventListener("visibilitychange", () => {
    if (!document.hidden) refresh(true);
  });

  // Cek pembaruan otomatis (diam-diam; popup hanya muncul kalau ada versi baru)
  setTimeout(() => checkUpdate(false), 2500);

  if (state.settings.autoEnable && !state.enabled) {
    enableMulti();
  }

  if (state.settings.antiAfk && !state.antiAfkRunning) {
    const ok = await startAntiAfk(true);
    if (!ok) {
      state.settings.antiAfk = false;
      renderSwitches();
      renderAfk();
      saveSettings();
    }
  }
}

window.addEventListener("DOMContentLoaded", init);
