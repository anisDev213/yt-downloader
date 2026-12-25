const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;
const { open } = window.__TAURI__.dialog;

const AUDIO_QUALITY = [
  ["320", "320 kbps"],
  ["192", "192 kbps"],
  ["128", "128 kbps"],
];
const LINK_PAUSE_MS = 500;

const ICONS = {
  open: '<polygon points="6 4 20 12 6 20 6 4"/>',
  folder: '<path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/>',
  retry: '<path d="M3 12a9 9 0 1 0 3-6.7L3 8"/><path d="M3 3v5h5"/>',
  cancel: '<path d="M18 6 6 18"/><path d="m6 6 12 12"/>',
  warning: '<path d="M10.3 3.9 1.8 18a2 2 0 0 0 1.7 3h17a2 2 0 0 0 1.7-3L13.7 3.9a2 2 0 0 0-3.4 0z"/><path d="M12 9v4"/><path d="M12 17h.01"/>',
  sun: '<circle cx="12" cy="12" r="4"/><path d="M12 2v2"/><path d="M12 20v2"/><path d="m4.9 4.9 1.4 1.4"/><path d="m17.7 17.7 1.4 1.4"/><path d="M2 12h2"/><path d="M20 12h2"/><path d="m4.9 19.1 1.4-1.4"/><path d="m17.7 6.3 1.4-1.4"/>',
  moon: '<path d="M12 3a6 6 0 0 0 9 9 9 9 0 1 1-9-9z"/>',
};

function icon(name) {
  return `<svg class="icon" viewBox="0 0 24 24" aria-hidden="true">${ICONS[name]}</svg>`;
}

const $ = (id) => document.getElementById(id);
const el = {
  banner: $("tool-banner"),
  url: $("url"),
  fetch: $("fetch"),
  themeToggle: $("theme-toggle"),
  linkMsg: $("link-msg"),
  details: $("details"),
  thumb: $("thumb"),
  title: $("title"),
  channel: $("channel"),
  summary: $("summary"),
  sizeLine: $("size-line"),
  playlistTools: $("playlist-tools"),
  itemsToggle: $("items-toggle"),
  selectAll: $("select-all"),
  selectedCount: $("selected-count"),
  items: $("items"),
  format: $("format"),
  quality: $("quality"),
  dest: $("dest"),
  browse: $("browse"),
  skipRow: $("skip-row"),
  skip: $("skip"),
  download: $("download"),
  queueCard: $("queue-card"),
  queue: $("queue"),
  queueEmpty: $("queue-empty"),
  cancelAll: $("cancel-all"),
};

let prefs = { dest: "", format: "mp4", quality: "best", skipDownloaded: true };
let info = null;
let fetchedUrl = "";
let requestId = 0;
let pauseTimer = null;
const jobs = new Map();
const pending = [];
const itemQualities = new Map();
let measureRun = 0;
const SIZE_WORKERS = 4;

function isYouTubeLink(text) {
  let url;
  try {
    url = new URL(/^https?:\/\//i.test(text) ? text : `https://${text}`);
  } catch {
    return false;
  }
  const host = url.hostname.replace(/^(www\.|m\.)/, "");
  if (host === "youtu.be") return url.pathname.length > 1;
  if (host !== "youtube.com") return false;
  if (url.pathname === "/watch") return Boolean(url.searchParams.get("v") || url.searchParams.get("list"));
  if (url.pathname === "/playlist") return Boolean(url.searchParams.get("list"));
  return /^\/(shorts|live)\/[^/]+/.test(url.pathname);
}

function formatDuration(seconds) {
  const total = Math.round(seconds);
  const h = Math.floor(total / 3600);
  const m = Math.floor((total % 3600) / 60);
  const s = String(total % 60).padStart(2, "0");
  return h > 0 ? `${h}:${String(m).padStart(2, "0")}:${s}` : `${m}:${s}`;
}

function formatBytes(bytes) {
  const units = ["B", "KiB", "MiB", "GiB", "TiB"];
  let value = bytes;
  let unit = 0;
  while (value >= 1024 && unit < units.length - 1) {
    value /= 1024;
    unit += 1;
  }
  return `${value.toFixed(unit === 0 ? 0 : 1)} ${units[unit]}`;
}

function showMessage(text, kind = "") {
  el.linkMsg.textContent = text;
  el.linkMsg.className = `msg ${kind}`.trim();
  el.linkMsg.hidden = !text;
}

function setPrimary(button, on) {
  button.classList.toggle("primary", on);
}

function updatePrimary() {
  setPrimary(el.fetch, !info);
  setPrimary(el.download, Boolean(info));
}

function setThumb(url) {
  if (url) {
    el.thumb.src = url;
    el.thumb.hidden = false;
  } else {
    el.thumb.removeAttribute("src");
    el.thumb.hidden = true;
  }
}

function hideDetails() {
  info = null;
  measureRun += 1;
  el.details.hidden = true;
  updatePrimary();
}

function estimateFor(qualities, value) {
  if (value === "best") return qualities[1]?.estimatedBytes ?? null;
  const limit = parseInt(value, 10);
  const top = qualities
    .slice(1)
    .find((q) => parseInt(q.value, 10) <= limit);
  return top ? top.estimatedBytes : null;
}

function updateSizeLine() {
  if (!info || info.kind !== "playlist" || el.format.value === "mp3") {
    el.sizeLine.hidden = true;
    return;
  }
  const selected = selectedItems();
  let total = 0;
  let sized = 0;
  let unknown = 0;
  let measured = 0;
  for (const item of selected) {
    if (!itemQualities.has(item.url)) continue;
    measured += 1;
    const bytes = itemQualities.get(item.url)
      ? estimateFor(itemQualities.get(item.url), el.quality.value)
      : null;
    if (bytes == null) {
      unknown += 1;
    } else {
      total += bytes;
      sized += 1;
    }
  }
  const count = selected.length;
  if (measured < count) {
    el.sizeLine.textContent = sized
      ? `Measuring sizes… ${measured} of ${count} · about ${formatBytes(total)} so far`
      : `Measuring sizes… ${measured} of ${count}`;
  } else if (sized === 0) {
    el.sizeLine.textContent = "Sizes unavailable for these videos";
  } else if (unknown === 0) {
    el.sizeLine.textContent = `Whole download: about ${formatBytes(total)} for ${count} videos`;
  } else {
    el.sizeLine.textContent = `Whole download: about ${formatBytes(total)} · ${unknown} of ${count} sizes unknown`;
  }
  el.sizeLine.hidden = count === 0;
}

async function measureSizes() {
  const run = ++measureRun;
  const urls = info.items.map((item) => item.url).filter((url) => !itemQualities.has(url));
  let next = 0;
  const worker = async () => {
    while (next < urls.length && run === measureRun) {
      const url = urls[next++];
      try {
        itemQualities.set(url, await invoke("item_qualities", { url }));
      } catch {
        itemQualities.set(url, null);
      }
      if (run === measureRun) updateSizeLine();
    }
  };
  await Promise.all(Array.from({ length: SIZE_WORKERS }, worker));
  if (run === measureRun) updateSizeLine();
}

function showDetails() {
  const isPlaylist = info.kind === "playlist";
  el.details.hidden = false;
  setThumb(info.thumbnail);
  el.title.textContent = info.title;
  el.channel.textContent = info.channel || "";
  el.channel.hidden = !info.channel;
  const summary = isPlaylist
    ? `${info.items.length} videos`
    : info.duration != null
      ? formatDuration(info.duration)
      : "";
  el.summary.textContent = summary;
  el.summary.hidden = !summary;
  el.playlistTools.hidden = !isPlaylist;
  el.items.hidden = !isPlaylist;
  el.skipRow.hidden = !isPlaylist;
  renderItems();
  el.selectAll.checked = true;
  setListOpen(true);
  updateSelection();
  fillQualities();
  updatePrimary();
  if (isPlaylist) measureSizes();
  updateSizeLine();
}

function setListOpen(open) {
  el.items.hidden = !open;
  el.itemsToggle.setAttribute("aria-expanded", String(open));
  el.itemsToggle.textContent = open ? "Hide list" : "Show list";
}

function renderItems() {
  el.items.innerHTML = "";
  if (info.kind !== "playlist") return;
  info.items.forEach((item, i) => {
    const li = document.createElement("li");
    const box = document.createElement("input");
    box.type = "checkbox";
    box.checked = true;
    box.dataset.index = String(i);
    box.addEventListener("change", updateSelection);
    li.append(box);
    if (item.thumbnail) {
      const thumb = document.createElement("img");
      thumb.className = "thumb-sm";
      thumb.alt = "";
      thumb.loading = "lazy";
      thumb.src = item.thumbnail;
      li.append(thumb);
    }
    const title = document.createElement("span");
    title.className = "title";
    title.textContent = `${item.index}. ${item.title}`;
    li.append(title);
    if (item.duration != null) {
      const duration = document.createElement("span");
      duration.className = "muted";
      duration.textContent = formatDuration(item.duration);
      li.append(duration);
    }
    el.items.appendChild(li);
  });
}

function checkboxes() {
  return [...el.items.querySelectorAll("input[type=checkbox]")];
}

function selectedItems() {
  if (info.kind !== "playlist") return info.items;
  return checkboxes()
    .filter((box) => box.checked)
    .map((box) => info.items[Number(box.dataset.index)]);
}

function updateSelection() {
  if (!info) return;
  if (info.kind === "playlist") {
    const boxes = checkboxes();
    const count = boxes.filter((box) => box.checked).length;
    el.selectAll.checked = count === boxes.length;
    el.selectAll.indeterminate = count > 0 && count < boxes.length;
    el.selectedCount.textContent = `${count} of ${boxes.length} selected`;
    el.download.disabled = count === 0;
  } else {
    el.download.disabled = false;
  }
  updateSizeLine();
}

async function fetchInfo() {
  const text = el.url.value.trim();
  if (!isYouTubeLink(text)) {
    showMessage("That isn't a YouTube video or playlist link.", "error");
    return;
  }
  if (text === fetchedUrl && info) return;
  const id = ++requestId;
  el.fetch.disabled = true;
  showMessage("Loading video info…", "loading");
  try {
    const result = await invoke("fetch_info", { url: text });
    if (id !== requestId) return;
    info = result;
    fetchedUrl = text;
    showMessage("");
    showDetails();
  } catch (e) {
    if (id !== requestId) return;
    hideDetails();
    showMessage(String(e), "error");
  } finally {
    if (id === requestId) el.fetch.disabled = false;
  }
}

function currentSettings() {
  return {
    dest: el.dest.value,
    format: el.format.value,
    quality: el.quality.value || prefs.quality,
    skipDownloaded: el.skip.checked,
  };
}

async function saveSettings() {
  prefs = currentSettings();
  try {
    await invoke("save_settings", { settings: prefs });
  } catch (e) {
    console.error(e);
  }
}

async function startDownloads() {
  const items = selectedItems().map((item) => ({ ...item, channel: info.channel || null }));
  if (items.length === 0) return;
  if (!el.dest.value) {
    showMessage("Choose a folder to save to.", "error");
    return;
  }
  const options = currentSettings();
  items.forEach((item) => pending.push({ item, options }));
  el.queueCard.hidden = false;
  try {
    await invoke("start_downloads", { options, items });
  } catch (e) {
    showMessage(String(e), "error");
  }
}

function actionButton(label, iconName, onClick) {
  const button = document.createElement("button");
  button.className = "small";
  button.innerHTML = `${icon(iconName)}<span>${label}</span>`;
  button.addEventListener("click", onClick);
  return button;
}

function buildRow(entry) {
  const li = document.createElement("li");
  li.className = "job";

  const thumb = document.createElement("img");
  thumb.className = "thumb-job";
  thumb.alt = "";
  thumb.loading = "lazy";

  const text = document.createElement("div");
  text.className = "info";
  const title = document.createElement("span");
  title.className = "title";
  const channel = document.createElement("span");
  channel.className = "channel";
  const bar = document.createElement("div");
  bar.className = "bar";
  const fill = document.createElement("span");
  bar.appendChild(fill);
  const detail = document.createElement("span");
  detail.className = "detail muted";
  const message = document.createElement("span");
  message.className = "msg";
  const technical = document.createElement("details");
  technical.className = "technical";
  const summary = document.createElement("summary");
  summary.textContent = "Show technical details";
  const log = document.createElement("pre");
  technical.append(summary, log);
  text.append(title, channel, bar, detail, message, technical);

  const side = document.createElement("div");
  side.className = "side";
  const badge = document.createElement("span");
  badge.className = "badge";
  const actions = document.createElement("div");
  actions.className = "actions";
  const row = { li, thumb, title, channel, badge, bar, fill, detail, message, technical, log, actions };
  row.open = actionButton("Open", "open", () => runFileAction("open_file", entry));
  row.reveal = actionButton("Show in folder", "folder", () => runFileAction("show_in_folder", entry));
  row.retry = actionButton("Retry", "retry", () => retry(entry));
  row.remove = actionButton("Remove from list", "cancel", () => removeFromList(entry));
  row.cancel = actionButton("Cancel", "cancel", () => invoke("cancel_job", { id: entry.job.id }));
  actions.append(row.open, row.reveal, row.retry, row.remove, row.cancel);
  side.append(badge, actions);

  li.append(thumb, text, side);
  return row;
}

async function runFileAction(command, entry) {
  try {
    await invoke(command, { path: entry.job.path });
  } catch (e) {
    entry.row.message.textContent = String(e);
    entry.row.message.hidden = false;
  }
}

async function retry(entry) {
  const { item, options } = entry;
  if (entry.historyId != null) {
    await invoke("remove_history", { id: entry.historyId }).catch(() => {});
  }
  removeRow(entry.key);
  pending.push({ item, options });
  try {
    await invoke("start_downloads", { options, items: [item] });
  } catch (e) {
    showMessage(String(e), "error");
  }
}

async function removeFromList(entry) {
  if (entry.historyId != null) {
    await invoke("remove_history", { id: entry.historyId }).catch((e) => {
      entry.row.message.textContent = String(e);
      entry.row.message.hidden = false;
    });
  }
  removeRow(entry.key);
}

function removeRow(key) {
  const entry = jobs.get(key);
  if (!entry) return;
  entry.row.li.remove();
  jobs.delete(key);
  updateQueue();
}

function progressText(job) {
  const parts = [`${Math.floor(job.progress)}%`];
  if (job.downloaded != null && job.total != null) {
    parts.push(`${formatBytes(job.downloaded)} of ${formatBytes(job.total)}`);
  }
  if (job.speed) parts.push(job.speed);
  if (job.eta) parts.push(`${job.eta} left`);
  return parts.join(" · ");
}

function statusLabel(job, entry) {
  if (entry.missing) return "File moved or deleted";
  if (job.status === "downloading") return job.stage || "Downloading";
  if (job.status === "queued") return "Queued";
  if (job.status === "done") return "Done";
  if (job.status === "failed") return "Failed";
  return "Cancelled";
}

function paintRow(entry) {
  const { job, row } = entry;
  const meta = entry.item || {};
  row.title.textContent = job.title;
  row.channel.textContent = meta.channel || "";
  row.channel.hidden = !meta.channel;
  if (meta.thumbnail) {
    row.thumb.src = meta.thumbnail;
    row.thumb.hidden = false;
  } else {
    row.thumb.removeAttribute("src");
    row.thumb.hidden = true;
  }
  if (job.historyId != null) entry.historyId = job.historyId;
  row.badge.textContent = statusLabel(job, entry);
  if (job.status === "failed") {
    row.badge.insertAdjacentHTML("afterbegin", icon("warning"));
  }
  row.badge.className = `badge ${entry.missing ? "missing" : job.status}`;
  const active = job.status === "queued" || job.status === "downloading";
  row.bar.hidden = !active;
  row.fill.style.width = `${job.progress}%`;
  row.detail.textContent = active ? progressText(job) : job.status === "done" ? job.message : "";
  row.detail.hidden = !row.detail.textContent;
  row.message.textContent = job.status === "failed" ? job.message : "";
  row.message.hidden = !row.message.textContent;
  row.log.textContent = job.status === "failed" ? job.detail || "" : "";
  row.technical.hidden = !row.log.textContent;
  row.cancel.hidden = !active;
  const finished = !active;
  row.open.hidden = job.status !== "done" || !job.path || entry.missing;
  row.reveal.hidden = job.status !== "done" || !job.path || entry.missing;
  row.retry.hidden = job.status !== "failed" || !entry.item;
  row.remove.hidden = !finished || entry.historyId == null || (job.status === "done" && !entry.missing);
  updateQueue();
}

function renderJob(job) {
  const key = `j${job.id}`;
  let entry = jobs.get(key);
  if (!entry) {
    const meta = pending.shift() || {};
    entry = { ...meta, key, job, row: null };
    entry.row = buildRow(entry);
    jobs.set(key, entry);
    el.queue.append(entry.row.li);
  }
  entry.job = job;
  paintRow(entry);
}

async function loadHistory() {
  const records = await invoke("load_history");
  for (const record of records) {
    const key = `h${record.id}`;
    const job = {
      id: null,
      title: record.item.title,
      status: record.status,
      progress: record.status === "done" ? 100 : 0,
      message: record.message,
      path: record.path,
      historyId: record.id,
    };
    const entry = {
      key,
      item: record.item,
      options: record.options,
      missing: record.missing,
      job,
      row: null,
    };
    entry.row = buildRow(entry);
    jobs.set(key, entry);
    el.queue.append(entry.row.li);
    paintRow(entry);
  }
  if (records.length) el.queueCard.hidden = false;
}

const FILTER_STATUSES = {
  all: null,
  active: ["queued", "downloading"],
  done: ["done"],
  failed: ["failed"],
};
let queueFilter = "all";

function matchesFilter(status, filter) {
  const statuses = FILTER_STATUSES[filter];
  return statuses === null || statuses.includes(status);
}

function updateQueue() {
  const statuses = [...jobs.values()].map(({ job }) => job.status);
  const activeCount = statuses.filter((s) => FILTER_STATUSES.active.includes(s)).length;
  el.cancelAll.hidden = activeCount < 2;

  const counts = { all: statuses.length };
  for (const filter of ["active", "done", "failed"]) {
    counts[filter] = statuses.filter((s) => matchesFilter(s, filter)).length;
  }
  for (const [filter, count] of Object.entries(counts)) {
    document.querySelector(`[data-count="${filter}"]`).textContent = String(count);
  }

  let visible = 0;
  for (const entry of jobs.values()) {
    const show = matchesFilter(entry.job.status, queueFilter);
    entry.row.li.hidden = !show;
    if (show) visible += 1;
  }
  el.queueEmpty.textContent = jobs.size === 0
    ? "No downloads yet."
    : "Nothing in this filter.";
  el.queueEmpty.hidden = visible > 0;
}

function setQueueFilter(filter) {
  queueFilter = filter;
  for (const button of document.querySelectorAll("#queue-filter .seg")) {
    button.setAttribute("aria-pressed", String(button.dataset.filter === filter));
  }
  updateQueue();
}

document.querySelectorAll("#queue-filter .seg").forEach((button) => {
  button.addEventListener("click", () => setQueueFilter(button.dataset.filter));
});

async function checkTools() {
  const status = await invoke("check_tools");
  const missing = [];
  if (!status.ytdlp) missing.push("yt-dlp (https://github.com/yt-dlp/yt-dlp/releases)");
  if (!status.ffmpeg) missing.push("ffmpeg (https://ffmpeg.org/download.html)");
  el.banner.hidden = missing.length === 0;
  el.banner.textContent = missing.length
    ? `Missing: ${missing.join(" and ")}. Put the .exe files in the app's folder or add them to PATH, then restart.`
    : "";
}

const AUDIO_OPTIONS = AUDIO_QUALITY.map(([value, label]) => ({ value, label, estimatedBytes: null }));

function fillQualities() {
  const list = el.format.value === "mp3" ? AUDIO_OPTIONS : info ? info.qualities : [];
  el.quality.innerHTML = "";
  for (const { value, label, estimatedBytes } of list) {
    const option = document.createElement("option");
    option.value = value;
    option.textContent = estimatedBytes != null
      ? `${label} · about ${formatBytes(estimatedBytes)}`
      : label;
    el.quality.appendChild(option);
  }
  const values = list.map((q) => q.value);
  el.quality.value = values.includes(prefs.quality) ? prefs.quality : values[0] || "";
}

el.url.addEventListener("input", () => {
  clearTimeout(pauseTimer);
  const text = el.url.value.trim();
  if (text !== fetchedUrl) hideDetails();
  if (!text) {
    showMessage("");
    return;
  }
  pauseTimer = setTimeout(() => {
    if (isYouTubeLink(text)) fetchInfo();
    else showMessage("That isn't a YouTube video or playlist link.", "error");
  }, LINK_PAUSE_MS);
});

el.url.addEventListener("keydown", (e) => {
  if (e.key === "Enter") {
    clearTimeout(pauseTimer);
    fetchInfo();
  }
});

el.fetch.addEventListener("click", () => {
  clearTimeout(pauseTimer);
  fetchInfo();
});

el.format.addEventListener("change", () => {
  fillQualities();
  updateSizeLine();
  saveSettings();
});

el.quality.addEventListener("change", () => {
  updateSizeLine();
  saveSettings();
});

el.itemsToggle.addEventListener("click", () => setListOpen(el.items.hidden));
el.skip.addEventListener("change", saveSettings);

el.browse.addEventListener("click", async () => {
  const picked = await open({ directory: true, defaultPath: el.dest.value || undefined });
  if (picked) {
    el.dest.value = picked;
    saveSettings();
  }
});

el.selectAll.addEventListener("change", () => {
  checkboxes().forEach((box) => {
    box.checked = el.selectAll.checked;
  });
  updateSelection();
});

el.download.addEventListener("click", startDownloads);
el.cancelAll.addEventListener("click", () => invoke("cancel_all"));

function applyTheme(theme) {
  document.documentElement.dataset.theme = theme;
  localStorage.setItem("theme", theme);
  const dark = theme === "dark";
  el.themeToggle.innerHTML = icon(dark ? "sun" : "moon");
  el.themeToggle.setAttribute("aria-label", dark ? "Switch to light theme" : "Switch to dark theme");
  el.themeToggle.title = dark ? "Light theme" : "Dark theme";
}

el.themeToggle.addEventListener("click", () => {
  applyTheme(document.documentElement.dataset.theme === "dark" ? "light" : "dark");
});

listen("job-update", (event) => renderJob(event.payload));

async function init() {
  applyTheme(document.documentElement.dataset.theme || "dark");
  prefs = await invoke("load_settings");
  el.dest.value = prefs.dest;
  el.format.value = prefs.format;
  el.skip.checked = prefs.skipDownloaded;
  fillQualities();
  updatePrimary();
  await loadHistory().catch((e) => console.error(e));
  updateQueue();
  await checkTools();
}

init();
