// Gameplay theater: chapter switching, progress, auto-advance and play-when-visible.

export function initTheater() {
  const theater = document.querySelector("[data-theater]");
  const video = document.getElementById("theater-video");
  const titleEl = document.getElementById("theater-active-title");
  const descEl = document.getElementById("theater-active-desc");
  const playBtn = theater?.querySelector("[data-theater-play]");
  const buttons = Array.from(document.querySelectorAll(".chapter[data-video-src]"));
  if (!theater || !video || buttons.length === 0) {
    return;
  }
  const reducedMotion = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
  let active = buttons.find((b) => b.getAttribute("aria-pressed") === "true") || buttons[0];
  let userPaused = false;

  function copyText(btn) {
    const title = btn.querySelector(".chapter-title");
    const desc = btn.querySelector(".chapter-desc");
    if (titleEl && title) titleEl.textContent = title.textContent;
    if (descEl && desc) descEl.textContent = desc.textContent;
  }

  function bar(btn) {
    return btn.querySelector(".chapter-progress span");
  }

  function select(btn, autoplay) {
    active = btn;
    buttons.forEach((b) => {
      b.setAttribute("aria-pressed", b === btn ? "true" : "false");
      const fill = bar(b);
      if (fill) fill.style.width = "0";
    });
    if (btn.dataset.videoPoster) video.poster = btn.dataset.videoPoster;
    if (video.getAttribute("src") !== btn.dataset.videoSrc) {
      video.src = btn.dataset.videoSrc;
    }
    copyText(btn);
    if (autoplay) play();
  }

  function play() {
    video.play().catch(() => theater.classList.remove("is-playing"));
  }

  video.addEventListener("play", () => theater.classList.add("is-playing"));
  video.addEventListener("pause", () => theater.classList.remove("is-playing"));
  video.addEventListener("timeupdate", () => {
    const fill = bar(active);
    if (fill && video.duration) fill.style.width = `${(video.currentTime / video.duration) * 100}%`;
  });
  video.addEventListener("ended", () => {
    const next = buttons[(buttons.indexOf(active) + 1) % buttons.length];
    select(next, true);
  });

  // Clicking the picture toggles playback; the centre button starts it.
  video.addEventListener("click", () => {
    if (video.paused) {
      userPaused = false;
      play();
    } else {
      userPaused = true;
      video.pause();
    }
  });
  playBtn?.addEventListener("click", () => {
    userPaused = false;
    play();
  });

  buttons.forEach((btn) => {
    btn.addEventListener("click", () => {
      userPaused = false;
      select(btn, true);
    });
  });

  // Muted footage plays only while the theater is on screen, never under reduced motion.
  if (!reducedMotion && "IntersectionObserver" in window) {
    new IntersectionObserver(
      (entries) => {
        for (const entry of entries) {
          if (entry.isIntersecting && !userPaused) play();
          else if (!entry.isIntersecting) video.pause();
        }
      },
      { threshold: 0.45 },
    ).observe(video);
  }

  window.addEventListener("tbg:lang-changed", () => copyText(active));
}
