import { applyLang, bindLanguageButtons, detectInitialLang } from "./i18n.js";
import { initDownloads } from "./downloads.js";
import { initTheater } from "./theater.js";
import { initGallery } from "./gallery.js";
import { initHeader, initHeroFilm, initReveal } from "./motion.js";

initHeader();
initReveal();
initHeroFilm();
bindLanguageButtons();
initTheater();
initGallery();
applyLang(detectInitialLang()).catch(() => {});
initDownloads().catch(() => {});
