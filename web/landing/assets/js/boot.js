// Marks the page as scripted before first paint, so reveal styles never flash visible content.
// An external file because the site's Content-Security-Policy blocks inline scripts.
document.documentElement.classList.add("js");
