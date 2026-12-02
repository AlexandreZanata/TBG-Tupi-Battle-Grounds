// Interactive real gameplay video theater switcher.

export function initTheater() {
  const video = document.getElementById("theater-video");
  const titleEl = document.getElementById("theater-active-title");
  const buttons = Array.from(document.querySelectorAll(".reel-btn[data-video-src]"));
  if (!video || buttons.length === 0) {
    return;
  }

  function selectReel(btn) {
    const src = btn.dataset.videoSrc;
    const poster = btn.dataset.videoPoster || "";
    const labelEl = btn.querySelector("[data-i18n]");
    buttons.forEach((b) => b.setAttribute("aria-pressed", b === btn ? "true" : "false"));
    if (poster) {
      video.poster = poster;
    }
    if (src && video.getAttribute("src") !== src) {
      const wasMuted = video.muted;
      video.src = src;
      video.muted = wasMuted;
      video.play().catch(() => {});
    }
    if (titleEl && labelEl) {
      titleEl.textContent = labelEl.textContent;
    }
  }

  buttons.forEach((btn) => {
    btn.addEventListener("click", () => selectReel(btn));
  });

  window.addEventListener("tbg:lang-changed", () => {
    const activeBtn = buttons.find((b) => b.getAttribute("aria-pressed") === "true") || buttons[0];
    const labelEl = activeBtn?.querySelector("[data-i18n]");
    if (titleEl && labelEl) {
      titleEl.textContent = labelEl.textContent;
    }
  });
}
