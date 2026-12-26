const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;
const $ = (id) => document.getElementById(id);
const BADGES = { flatpak: "Flatpak", "flatpak-remove": "Удаление", winget: "WinGet", store: "Store", github: "GitHub", manual: "Вручную", uninstall: "Удаление", onedrive: "Удаление", remove: "Удаление", region: "Настройка" };
const COPY_ICON = '<svg viewBox="0 0 24 24" aria-hidden="true"><rect x="9" y="9" width="11" height="11" rx="2"/><path d="M5 15V5a1 1 0 0 1 1-1h9"/></svg>';
const DONE_ICON = '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M5 13l4 4L19 7"/></svg>';

let sections = [];
let current = 0;
let settings = {};
let running = false;
let packageSource = "winget";
const selected = new Set();

// Весь текст вставляется через textContent, а не как HTML.
function el(tag, props = {}, ...children) {
  const node = Object.assign(document.createElement(tag), props);
  node.append(...children);
  return node;
}

const fail = (error) => { $("status").textContent = String(error); };

function updateCount() {
  if (!running) $("install").textContent = `Установить (${selected.size})`;
}

const query = () => $("filter").value.trim().toLowerCase();
const GLOBE = "data:image/svg+xml," + encodeURIComponent('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#3b82f6" stroke-width="1.8"><circle cx="12" cy="12" r="9"/><path d="M3 12h18M12 3c3 3 3 15 0 18M12 3c-3 3-3 15 0 18"/></svg>');

// Что сейчас на экране: текущий раздел или результаты поиска по всем разделам.
function visible() {
  const text = query();
  if (!text) return sections[current]?.items || [];
  return sections.flatMap((s) => s.items).filter((i) => `${i.name} ${i.note || ""} ${i.command || ""}`.toLowerCase().includes(text));
}

function renderNav() {
  $("sections").replaceChildren(...sections.map((s, i) => {
    const picked = s.items.filter((x) => selected.has(x)).length;
    return el("button", { className: i === current && !query() ? "active" : "", onclick: () => { current = i; $("filter").value = ""; render(); } },
      el("span", { textContent: s.name }),
      el("span", { className: "count" + (picked ? " picked" : ""), textContent: picked || s.items.length }));
  }));
}

function render() {
  renderNav();
  const text = query();
  const items = visible();
  $("addItem").hidden = $("removeSection").hidden = !!text;
  $("addItem").textContent = isCommands(sections[current]) ? "+ Команда" : "+ Программа";
  $("all").hidden = items.length > 0 && items.every((i) => i.source === "command");
  $("title").textContent = text ? "Поиск" : sections[current]?.name || "Нет разделов";
  const nodes = text
    ? sections.flatMap((s) => {
        const found = s.items.filter((i) => items.includes(i));
        return found.length ? [el("h3", { textContent: s.name }), ...found.map(card)] : [];
      })
    : grouped(items);
  $("cards").replaceChildren(...(nodes.length ? nodes : [el("div", { className: "empty", textContent: text ? "Ничего не найдено" : "Здесь пока пусто" })]));
  updateCount();
}

// Карточки одного подраздела идут под общим заголовком.
function grouped(items) {
  const groups = [...new Set(items.map((i) => i.group || ""))];
  return groups.flatMap((name) => [
    ...(name ? [el("h3", { textContent: name })] : []),
    ...items.filter((i) => (i.group || "") === name).map(card),
  ]);
}

const isCommands = (section) => !!section && (section.name === "Команды" || (section.items.length > 0 && section.items.every((i) => i.source === "command")));

function trashButton(item) {
  const remove = el("button", { className: "trash", title: "Убрать из списка", ariaLabel: "Убрать из списка", onclick: () => {
    if (!confirm(`Убрать «${item.name}» из списка?`)) return;
    selected.delete(item);
    const owner = sections.find((s) => s.items.includes(item));
    owner.items.splice(owner.items.indexOf(item), 1);
    save();
  } });
  remove.append($("removeSection").firstElementChild.cloneNode(true));
  return remove;
}

// Команда с кнопкой «копировать», как блок кода в Telegram.
function commandCard(item) {
  const copy = el("button", { className: "copy", title: "Копировать", ariaLabel: "Копировать", innerHTML: COPY_ICON });
  const run = async () => {
    try {
      await navigator.clipboard.writeText(item.command || "");
      copy.innerHTML = DONE_ICON;
      $("status").textContent = `Скопировано: ${item.name}`;
      setTimeout(() => (copy.innerHTML = COPY_ICON), 1500);
    } catch (error) {
      fail(error);
    }
  };
  copy.onclick = run;
  const code = el("pre", { textContent: item.command || "", title: "Нажмите, чтобы скопировать", onclick: () => { if (!String(getSelection())) run(); } });
  return el("div", { className: "card command" },
    el("div", { className: "head" }, el("b", { textContent: item.name }), trashButton(item)),
    el("div", { className: "code" }, code, copy),
    el("small", { textContent: item.note || "" }));
}

// Значки общие с Windows: ID и ссылки Linux ведут на тот же значок.
const ICON_ALIASES = {
  "org.telegram.desktop": "Telegram.TelegramDesktop", "com.rtosta.zapzap": "9NKSQGP7F2NH", "com.discordapp.Discord": "Discord.Discord",
  "com.spotify.Client": "Spotify.Spotify", "org.videolan.VLC": "VideoLAN.VLC", "com.anydesk.Anydesk": "AnyDesk.AnyDesk",
  "com.termius.Termius": "Termius.Termius", "org.deluge_torrent.deluge": "DelugeTeam.Deluge", "com.valvesoftware.Steam": "Valve.Steam",
  "com.google.Chrome": "Google.Chrome", "ru.yandex.Browser": "Yandex.Browser", "org.mozilla.firefox": "Mozilla.Firefox",
  "flclashx/FlClashX": "pluralplay/FlClashX", "clash-verge-rev/clash-verge-rev": "ClashVergeRev.ClashVergeRev",
  "https://adguard.com/adguard-linux/overview.html": "AdGuard.AdGuard",
  "https://learn.chatgpt.com/docs/linux/linux-app": "OpenAI.ChatGPT", "https://code.claude.com/docs/en/desktop-linux": "Anthropic.Claude",
  "https://cursor.com/downloads": "Anysphere.Cursor", "https://antigravity.google/download": "Google.Antigravity",
  "https://www.trae.ai/download": "ByteDance.Trae", "https://gemini.google.com/": "Google.GeminiDesktop",
  "https://www.perplexity.ai/": "9P9XG917PWCJ", "https://chat.qwen.ai/": "Alibaba.Qwen", "https://www.kimi.com/": "MoonshotAI.Kimi",
};
function iconKey(item) {
  const keys = [item.ids?.[0], item.site].map((k) => ICON_ALIASES[k] || k);
  return keys.find((k) => window.ICONS[k]) || keys[0];
}

function card(item) {
  if (item.source === "command") return commandCard(item);
  const box = el("input", { type: "checkbox", checked: selected.has(item) });
  const node = el("div", { className: "card" + (selected.has(item) ? " on" : "") });
  box.onchange = () => {
    box.checked ? selected.add(item) : selected.delete(item);
    node.classList.toggle("on", box.checked);
    renderNav();
    updateCount();
  };
  // Щелчок по любому свободному месту карточки тоже ставит галочку.
  node.onclick = (e) => { if (!e.target.closest("button, label, input")) box.click(); };
  const links = el("div", { className: "row" }, el("small", { className: "chip", textContent: BADGES[item.source] || item.source }));
  if (item.site) {
    links.append(el("button", { className: "link", textContent: "Перейти на сайт ↗", onclick: () => invoke("open_site", { url: item.site }).catch(fail) }));
  }
  else if (["winget", "store", "flatpak"].includes(item.source)) {
    const url = `https://duckduckgo.com/?q=${encodeURIComponent(item.name + " официальный сайт скачать")}`;
    links.append(el("button", { className: "link", textContent: "Найти сайт ↗", onclick: () => invoke("open_site", { url }).catch(fail) }));
  }
  links.append(trashButton(item));
  const key = iconKey(item);
  const icon = item.source === "region" ? GLOBE : window.ICONS[key];
  const avatar = el("span", { className: "avatar", textContent: icon ? "" : [...item.name][0] || "?" });
  const black = window.MONO_ICONS.includes(key);
  if (icon) avatar.append(el("img", { src: icon, alt: "", className: black ? "black" : "" }));
  node.append(el("label", {}, avatar, el("span", { textContent: item.name }), box), el("small", { textContent: item.note || "" }), links);
  return node;
}

function save() {
  render();
  invoke("save_list", { sections }).catch(fail);
}

$("all").onclick = () => {
  const items = visible();
  const check = items.some((i) => i.source !== "command" && !selected.has(i));
  items.filter((i) => i.source !== "command").forEach((i) => (check ? selected.add(i) : selected.delete(i)));
  render();
};

$("addSection").onclick = () => { $("sectionName").value = ""; $("sectionDialog").returnValue = ""; $("sectionDialog").showModal(); };
$("sectionDialog").onclose = () => {
  const name = $("sectionName").value.trim();
  if ($("sectionDialog").returnValue !== "ok" || !name) return;
  sections.push({ name, items: [] });
  current = sections.length - 1;
  save();
};

$("removeSection").onclick = () => {
  const section = sections[current];
  if (!section || !confirm(`Удалить раздел «${section.name}» со всеми карточками?`)) return;
  section.items.forEach((i) => selected.delete(i));
  sections.splice(current, 1);
  current = 0;
  save();
};

$("addItem").onclick = () => {
  if (!sections[current]) return;
  $("itemDialog").querySelector("form").reset();
  $("itemSource").value = isCommands(sections[current]) ? "command" : packageSource;
  showItemFields();
  $("results").replaceChildren();
  $("itemDialog").returnValue = "";
  $("itemDialog").showModal();
};

async function search() {
  $("results").textContent = "Ищу...";
  try {
    const found = await invoke("search_packages", { query: $("query").value });
    $("results").replaceChildren(...found.map((p) => el("button", {
      type: "button",
      textContent: `${p.name} — ${p.id} [${p.source}]`,
      onclick: () => { $("itemName").value = p.name; $("itemId").value = p.id; $("itemSource").value = p.source; showItemFields(); },
    })));
    if (!found.length) $("results").textContent = "Ничего не найдено";
  } catch (error) {
    $("results").textContent = String(error);
  }
}
$("search").onclick = search;
$("query").onkeydown = (e) => { if (e.key === "Enter") { e.preventDefault(); search(); } };

// Для команды нужны только название и текст.
function showItemFields() {
  const command = $("itemSource").value === "command";
  [$("query").parentElement, $("results"), $("itemId"), $("itemAsset"), $("itemSite")].forEach((node) => (node.hidden = command));
  $("itemCommand").hidden = !command;
  $("itemTitle").textContent = command ? "Новая команда" : "Новая программа";
}
$("itemSource").onchange = showItemFields;

$("itemDialog").onclose = () => {
  if ($("itemDialog").returnValue !== "ok") return;
  const source = $("itemSource").value;
  if (source === "command") {
    const command = $("itemCommand").value.trim();
    if (!command) return alert("Впишите команду.");
    sections[current].items.push({ name: $("itemName").value.trim(), group: $("itemGroup").value.trim(), source, ids: [], command });
    return save();
  }
  const id = $("itemId").value.trim();
  let site = $("itemSite").value.trim();
  if (source === "github" && !site) site = `https://github.com/${id}/releases/latest`;
  if ((source === "manual" && !site) || (source !== "manual" && !id) || (source === "github" && !$("itemAsset").value.trim())) {
    alert("Не все поля заполнены: для сайта нужна ссылка, для GitHub нужны репозиторий и имя файла, для остальных ID.");
    return;
  }
  sections[current].items.push({ name: $("itemName").value.trim(), group: $("itemGroup").value.trim(), source, ids: source === "manual" ? [] : [id], asset: $("itemAsset").value.trim(), site });
  save();
};

$("filter").oninput = render;

// Порядок цветов в темах как в THEME_KEYS из themes.js.
const GROUPS = { consoles: "Приставки", computers: "Компьютеры", arcade: "Аркады", terminals: "Терминалы", audio: "Аудиотехника", landscapes: "Природа", metals: "Металлы", stone: "Камень", wood: "Дерево", paper: "Бумага" };
const THEMES = window.THEMES;
const DEFAULT_PALETTE = "asus/rogally";

const isDark = () => settings.theme === "dark" || ((settings.theme || "system") === "system" && matchMedia("(prefers-color-scheme: dark)").matches);
// Пока тему не выбирали, стоит ASUS ROG Ally.
const palette = () => THEMES.some((t) => t.k === settings.palette) ? settings.palette : DEFAULT_PALETTE;

function applySettings() {
  const dark = isDark();
  const theme = THEMES.find((t) => t.k === palette());
  const root = document.documentElement;
  root.dataset.theme = dark ? "dark" : "light";
  root.style.colorScheme = dark ? "dark" : "light";
  (dark ? theme.d : theme.l).forEach((value, i) => root.style.setProperty(`--${window.THEME_KEYS[i]}`, value));
}

function swatch(theme) {
  const colors = Object.fromEntries((isDark() ? theme.d : theme.l).map((v, i) => [window.THEME_KEYS[i], v]));
  const preview = el("span", { className: "preview" }, ...[["sidebar", "28%"], ["ground", "30%"], ["card", "30%"], ["detail", "12%"]].map(([key, width]) => {
    const part = el("i");
    part.style.cssText = `width:${width};background:${colors[key]}`;
    return part;
  }));
  return el("button", {
    type: "button",
    className: "swatch" + (palette() === theme.k ? " active" : ""),
    onclick: () => { changeSettings({ palette: theme.k }); renderThemes(); },
  }, preview, theme.n);
}

function renderThemes() {
  const list = $("themes");
  const scroll = list.scrollTop;
  const text = $("themeFilter").value.trim().toLowerCase();
  const found = THEMES.filter((t) => `${t.n} ${t.k} ${GROUPS[t.g] || ""}`.toLowerCase().includes(text));
  list.replaceChildren(...Object.keys(GROUPS).flatMap((group) => {
    const items = found.filter((t) => t.g === group);
    return items.length ? [el("h4", { textContent: GROUPS[group] }), ...items.map(swatch)] : [];
  }));
  list.scrollTop = scroll;
  [...$("modes").children].forEach((b) => b.classList.toggle("active", b.dataset.mode === (settings.theme || "system")));
}

function changeSettings(patch) {
  Object.assign(settings, patch);
  applySettings();
  invoke("save_settings", { settings }).catch(fail);
}

matchMedia("(prefers-color-scheme: dark)").onchange = applySettings;
$("openSettings").onclick = () => {
  $("themeFilter").value = "";
  renderThemes();
  $("settingsDialog").showModal();
};
[...$("modes").children].forEach((b) => (b.onclick = () => { changeSettings({ theme: b.dataset.mode }); renderThemes(); }));
$("themeFilter").oninput = renderThemes;
$("themeFilter").onkeydown = (e) => { if (e.key === "Enter") e.preventDefault(); };

function replaceList(list) {
  sections = list;
  current = 0;
  $("filter").value = "";
  selected.clear();
  $("back").onclick();
  render();
}

$("reset").onclick = async () => {
  if (!confirm("Вернуть стандартные разделы и программы? Ваши изменения в списке пропадут.")) return;
  try {
    replaceList(await invoke("reset_list"));
    $("status").textContent = "Стандартный список возвращён. Прежний сохранён в programs.backup.json.";
  } catch (error) {
    fail(error);
  }
};

$("export").onclick = async () => {
  try {
    const path = await invoke("export_config");
    if (path) $("status").textContent = `Сохранено: ${path}`;
  } catch (error) {
    fail(error);
  }
};

$("import").onclick = async () => {
  if (!confirm("Импорт заменит список и оформление. Открывайте только свои файлы. Продолжить?")) return;
  try {
    const config = await invoke("import_config");
    if (!config) return;
    settings = config.settings;
    applySettings();
    replaceList(config.sections);
    $("status").textContent = "Настройки загружены из файла.";
  } catch (error) {
    fail(error);
  }
};

function showLog(visible) {
  $("log").hidden = !visible;
  $("cards").hidden = visible;
  $("back").hidden = !visible || running;
  ["filter", "all", "addItem", "removeSection", "addSection", "export", "import", "reset"].forEach((id) => ($(id).disabled = visible));
  $("sections").inert = visible;
}
$("back").onclick = () => { showLog(false); updateCount(); $("install").disabled = false; };

$("install").onclick = async () => {
  if (running) {
    invoke("stop");
    $("status").textContent = "Остановлюсь после текущего пакета...";
    return;
  }
  const items = sections.flatMap((s) => s.items).filter((i) => selected.has(i));
  if (!items.length) return fail("Сначала отметьте, что нужно сделать.");
  running = true;
  $("log").textContent = "";
  $("install").textContent = "Остановить";
  $("status").textContent = packageSource === "flatpak" ? "Идёт установка. Если спросят пароль, введите его." : "Идёт установка. Отвечайте «Да» на запросы Windows.";
  showLog(true);
  try {
    const errors = await invoke("install", { items });
    $("status").textContent = `Готово. Ошибок: ${errors}. Журнал: winsetup.log рядом с приложением.`;
  } catch (error) {
    fail(error);
  }
  running = false;
  $("back").hidden = false;
  $("install").disabled = true;
  updateCount();
};

// В Linux свои источники установки и тексты.
function useLinux() {
  document.title = "Настройка Linux";
  document.querySelector("h1").textContent = "Настройка Linux";
  $("query").placeholder = "Поиск на Flathub: obs, gimp, zoom";
  $("itemAsset").placeholder = "Для GitHub: окончания имён, например amd64.deb,amd64.AppImage";
  $("itemSite").placeholder = "Сайт для ручного скачивания (https://...)";
  $("itemCommand").placeholder = "Команда для терминала";
  document.querySelector("[data-mode=system]").textContent = "Как в системе";
  const options = [["flatpak", "Flatpak (Flathub)"], ["github", "GitHub (последний релиз)"], ["manual", "Только сайт (вручную)"], ["flatpak-remove", "Удалить приложение Flatpak"], ["command", "Команда (для копирования)"]];
  $("itemSource").replaceChildren(...options.map(([value, text]) => el("option", { value, textContent: text })));
  packageSource = "flatpak";
}

(async () => {
  await listen("log", (event) => {
    $("log").append(event.payload + "\n");
    $("log").scrollTop = $("log").scrollHeight;
  });
  const linux = (await invoke("platform")) !== "windows";
  if (linux) useLinux();
  settings = await invoke("load_settings");
  applySettings();
  sections = await invoke("load_list");
  render();
})().catch(fail);
