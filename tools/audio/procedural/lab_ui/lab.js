import { drawPlots, clearPlots } from "/plots.js";

const elements = Object.fromEntries([...document.querySelectorAll("[id]")].map((node) => [node.id, node]));
const { category, species, behavior, search, status } = elements;
const currentAudio = elements["current-audio"];
const comparisonAudio = elements["comparison-audio"];
const analysisStatus = elements["analysis-status"];
const reviewMessage = elements["review-message"];
const number = new Intl.NumberFormat("en");
const filters = [category, species, behavior, status, search];

let library = [];
let criteria = [];
let active = null;
let analysisRequest = null;

function pretty(value) {
  return (value || "").replace(/[-_]/g, " ").replace(/(^| )\p{L}/gu, (character) => character.toUpperCase());
}

function title(record) {
  return [pretty(record.target), pretty(record.behavior)].filter(Boolean).join(" · ");
}

function setError(message = "") {
  elements.error.textContent = message;
  elements.error.hidden = !message;
}

async function request(path, body, signal) {
  const options = body === undefined ? { signal } : {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(body),
  };
  const result = await fetch(path, options);
  if (!result.ok) {
    const details = await result.json().catch(() => ({}));
    throw new Error(details.error || `Audio Lab request failed (${result.status})`);
  }
  return result;
}

async function json(path, body, signal) {
  return (await request(path, body, signal)).json();
}

function options(select, pairs, preserve = true) {
  const desired = preserve ? select.value : "";
  select.replaceChildren(...pairs.map(([value, label]) => new Option(label, value)));
  if (pairs.some(([value]) => value === desired)) select.value = desired;
}

function filterOptions(select, records, key, blank) {
  const distinct = [...new Set(records.map((record) => record[key]).filter(Boolean))].sort();
  options(select, [["", blank], ...distinct.map((value) => [value, pretty(value)])]);
}

function visible(record) {
  const review = record.review;
  const needle = search.value.trim().toLowerCase();
  const label = [title(record), record.category, record.method, record.seed].map(String).join(" ").toLowerCase();
  return (!category.value || record.category === category.value)
    && (!species.value || (record.kind === "species" && record.target === species.value))
    && (!behavior.value || record.behavior === behavior.value)
    && (!status.value || (status.value === "favorite" ? review.favorite : review.status === status.value))
    && label.includes(needle);
}

function catalog() {
  const visibleRows = library.filter(visible);
  const approved = library.filter((record) => record.review.status === "approved").length;
  elements.totals.textContent = `${library.length} candidates · ${approved} approved`;
  elements.export.textContent = approved ? `Export approved (${approved})` : "Export approved";
  elements.export.disabled = !approved;
  elements["no-results"].textContent = library.length
    ? "No candidates match those filters."
    : "Build the pilot library to begin an audition.";
  elements["no-results"].hidden = visibleRows.length > 0;
  elements.candidates.replaceChildren(...visibleRows.map((record) => {
    const button = document.createElement("button");
    const name = document.createElement("span");
    const detail = document.createElement("span");
    const state = record.review;
    button.className = "cue";
    button.type = "button";
    button.setAttribute("aria-pressed", String(record.id === active?.id));
    name.className = "cue-title";
    name.textContent = title(record);
    detail.className = "cue-detail";
    detail.textContent = [
      pretty(record.method), `Seed ${record.seed}`, pretty(state.status),
      state.favorite ? "Favorite" : "",
    ].filter(Boolean).join(" · ");
    button.append(name, detail);
    button.addEventListener("click", () => select(record, true));
    return button;
  }));
}

function renderReview(record) {
  const review = record.review;
  elements["cue-status"].textContent = pretty(review.status);
  elements["cue-status"].dataset.status = review.status;
  elements.favorite.checked = review.favorite;
  elements.notes.value = review.notes;
  elements.criteria.replaceChildren(...criteria.map((criterion) => {
    const label = document.createElement("label");
    const control = document.createElement("select");
    label.textContent = criterion;
    control.dataset.criterion = criterion;
    options(control, [
      ["", "Unrated"], ["1", "1 · Poor"], ["2", "2 · Fair"], ["3", "3 · Adequate"],
      ["4", "4 · Good"], ["5", "5 · Excellent"],
    ]);
    control.value = review.ratings[criterion] || "";
    label.append(control);
    return label;
  }));
}

function audioPath(id, baseline = false) {
  return `/api/${baseline ? "baseline" : "audio"}?id=${encodeURIComponent(id)}`;
}

function compare() {
  comparisonAudio.pause();
  const choice = elements.comparison.value;
  const message = elements["no-comparison"];
  comparisonAudio.hidden = !choice;
  message.hidden = !!choice;
  message.textContent = "No baseline or alternate take is available.";
  if (choice) {
    comparisonAudio.src = choice === "baseline" ? audioPath(active.id, true) : audioPath(choice);
  } else {
    comparisonAudio.removeAttribute("src");
    comparisonAudio.load();
  }
}

async function inspectSignal(record) {
  analysisRequest?.abort();
  const controller = new AbortController();
  analysisRequest = controller;
  clearPlots();
  analysisStatus.textContent = "Reading WAV master…";
  try {
    const data = await json(`/api/analysis?id=${encodeURIComponent(record.id)}`, undefined, controller.signal);
    if (analysisRequest !== controller) return;
    drawPlots(data);
    analysisStatus.textContent = "WAV master";
  } catch (error) {
    if (analysisRequest !== controller || error.name === "AbortError") return;
    analysisStatus.textContent = error.message;
  }
}

function select(record, preserveFocus = false) {
  if (!record) return;
  active = record;
  setError();
  elements.empty.hidden = true;
  elements.candidate.hidden = false;
  elements.title.textContent = title(record);
  elements.summary.textContent = [
    pretty(record.category), pretty(record.method), `Seed ${record.seed}`, `${record.duration_seconds.toFixed(2)} s`,
    `${number.format(record.sample_rate)} Hz`, record.channels === 2 ? "Stereo" : "Mono", record.loop ? "Loop" : "",
  ].filter(Boolean).join(" · ");
  currentAudio.src = audioPath(record.id);
  const alternatives = library.filter((candidate) =>
    candidate.kind === record.kind && candidate.target === record.target
    && candidate.behavior === record.behavior && candidate.id !== record.id);
  const selections = record.baseline ? [["baseline", "Shipped baseline"]] : [];
  selections.push(...alternatives.map((candidate) => [
    candidate.id, `${pretty(candidate.method)} · Seed ${candidate.seed}`,
  ]));
  options(elements.comparison, selections.length ? selections : [["", "No comparison"]], false);
  elements.comparison.disabled = !selections.length;
  compare();
  elements.seed.value = record.seed;
  options(elements.method, record.methods.map((method) => [method, pretty(method)]));
  elements.method.value = record.method;
  reviewMessage.textContent = "";
  renderReview(record);
  catalog();
  if (preserveFocus) elements.candidates.querySelector('[aria-pressed="true"]')?.focus();
  inspectSignal(record);
}

async function refresh(id) {
  const data = await json("/api/catalog");
  library = data.candidates;
  criteria = data.criteria;
  filterOptions(category, library, "category", "All categories");
  filterOptions(species, library.filter((record) => record.kind === "species"), "target", "All species");
  filterOptions(behavior, library, "behavior", "All behaviors");
  const recorded = library.find((record) => record.id === id);
  if (recorded && !visible(recorded)) filters.forEach((control) => { control.value = ""; });
  select(recorded || library.find(visible));
  catalog();
}

for (const element of filters) element.addEventListener(element === search ? "input" : "change", catalog);
elements.comparison.addEventListener("change", compare);
comparisonAudio.addEventListener("error", () => {
  if (!elements.comparison.value) return;
  elements["no-comparison"].textContent = "This comparison file is unavailable.";
  elements["no-comparison"].hidden = false;
});
currentAudio.addEventListener("play", () => comparisonAudio.pause());
comparisonAudio.addEventListener("play", () => currentAudio.pause());

elements["variant-form"].addEventListener("submit", async (event) => {
  event.preventDefault();
  if (!active) return;
  const button = elements.render;
  button.disabled = true;
  button.textContent = "Rendering…";
  setError();
  try {
    const result = await json("/api/variant", {
      id: active.id,
      method: elements.method.value,
      seed: Number(elements.seed.value),
    });
    await refresh(result.id);
  } catch (error) {
    setError(error.message);
  } finally {
    button.disabled = false;
    button.textContent = "Render variation";
  }
});

elements["review-form"].addEventListener("submit", async (event) => {
  event.preventDefault();
  if (!active) return;
  const record = active;
  const buttons = [...elements["review-form"].querySelectorAll("button")];
  const ratings = Object.fromEntries([...elements.criteria.querySelectorAll("select")]
    .filter((control) => control.value)
    .map((control) => [control.dataset.criterion, Number(control.value)]));
  buttons.forEach((button) => { button.disabled = true; });
  setError();
  try {
    record.review = await json("/api/review", {
      id: record.id,
      status: event.submitter?.value || record.review.status,
      favorite: elements.favorite.checked,
      notes: elements.notes.value,
      ratings,
    });
    if (active === record) {
      renderReview(record);
      reviewMessage.textContent = "Review saved.";
    }
    catalog();
  } catch (error) {
    setError(error.message);
  } finally {
    buttons.forEach((button) => { button.disabled = false; });
  }
});

elements.export.addEventListener("click", async () => {
  elements.export.disabled = true;
  setError();
  try {
    const response = await request("/api/export", {});
    const url = URL.createObjectURL(await response.blob());
    const download = document.createElement("a");
    download.href = url;
    download.download = "origins-approved.zip";
    document.body.append(download);
    download.click();
    download.remove();
    setTimeout(() => URL.revokeObjectURL(url), 1000);
  } catch (error) {
    setError(error.message);
  } finally {
    catalog();
  }
});

refresh().catch((error) => {
  elements.totals.textContent = "Library unavailable";
  setError(error.message);
});
