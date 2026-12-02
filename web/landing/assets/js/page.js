import { applyLang, bindLanguageButtons, detectInitialLang } from "./i18n.js";

bindLanguageButtons();
applyLang(detectInitialLang()).catch(() => {});
