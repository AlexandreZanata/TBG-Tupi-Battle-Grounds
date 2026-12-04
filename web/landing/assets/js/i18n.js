// Bilingual i18n controller for TBG Origins landing & legal pages.

const STORAGE_KEY = "tbg_origins_web_lang";
const VALID_LANGS = new Set(["pt-BR", "en"]);
const cache = new Map();

export function detectInitialLang() {
  try {
    const saved = window.localStorage.getItem(STORAGE_KEY);
    if (saved && VALID_LANGS.has(saved)) {
      return saved;
    }
  } catch {
    // Ignore storage denial in locked-down browsers.
  }
  const nav = (navigator.language || "pt-BR").toLowerCase();
  return nav.startsWith("pt") ? "pt-BR" : "en";
}

// The release stamps this module's URL with its cache key (origins-landing-cache-key.py);
// the dictionaries share it so a returning visitor never mixes two releases.
const RELEASE_QUERY = new URL(import.meta.url).search;

async function loadDict(lang) {
  const normalized = VALID_LANGS.has(lang) ? lang : "pt-BR";
  if (cache.has(normalized)) {
    return cache.get(normalized);
  }
  const resp = await fetch(`/assets/i18n/${normalized}.json${RELEASE_QUERY}`);
  if (!resp.ok) {
    throw new Error(`Missing i18n dictionary for ${normalized}`);
  }
  const dict = await resp.json();
  cache.set(normalized, dict);
  return dict;
}

export async function applyLang(lang) {
  const active = VALID_LANGS.has(lang) ? lang : "pt-BR";
  try {
    window.localStorage.setItem(STORAGE_KEY, active);
  } catch {
    // Ignore storage denial.
  }
  document.documentElement.lang = active;

  document.querySelectorAll(".lang-switch button[data-lang]").forEach((btn) => {
    btn.setAttribute("aria-pressed", btn.dataset.lang === active ? "true" : "false");
  });

  const dict = await loadDict(active);
  document.querySelectorAll("[data-i18n]").forEach((el) => {
    const key = el.getAttribute("data-i18n");
    if (key && Object.hasOwn(dict, key)) {
      if (el.hasAttribute("data-i18n-html")) {
        el.innerHTML = dict[key];
      } else {
        el.textContent = dict[key];
      }
    }
  });

  document.querySelectorAll("[data-i18n-attr]").forEach((el) => {
    const pairs = (el.getAttribute("data-i18n-attr") || "").split(",");
    for (const pair of pairs) {
      const [attr, key] = pair.split("=");
      if (attr && key && Object.hasOwn(dict, key.trim())) {
        el.setAttribute(attr.trim(), dict[key.trim()]);
      }
    }
  });

  window.dispatchEvent(new CustomEvent("tbg:lang-changed", { detail: { lang: active, dict } }));
  return dict;
}

export function bindLanguageButtons() {
  document.querySelectorAll(".lang-switch button[data-lang]").forEach((btn) => {
    btn.addEventListener("click", () => {
      applyLang(btn.dataset.lang).catch(() => {});
    });
  });
}
