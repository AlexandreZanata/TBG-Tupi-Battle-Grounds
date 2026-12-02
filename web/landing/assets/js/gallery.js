// Accessible screenshot gallery lightbox with Esc and arrow navigation.

export function initGallery() {
  const cards = Array.from(document.querySelectorAll(".shot-card[data-shot-src]"));
  const dialog = document.getElementById("lightbox");
  const img = document.getElementById("lightbox-img");
  const caption = document.getElementById("lightbox-caption");
  const closeBtn = document.getElementById("lightbox-close");
  const prevBtn = document.getElementById("lightbox-prev");
  const nextBtn = document.getElementById("lightbox-next");
  if (!dialog || !img || !caption || cards.length === 0) {
    return;
  }

  dialog.setAttribute("aria-labelledby", caption.id);
  const controls = [prevBtn, nextBtn, closeBtn].filter(Boolean);
  let currentIndex = 0;
  let trigger = null;

  function showAt(idx) {
    currentIndex = (idx + cards.length) % cards.length;
    const card = cards[currentIndex];
    img.src = card.dataset.shotSrc || "";
    img.alt = card.querySelector("img")?.alt || "";
    const textEl = card.querySelector(".shot-caption");
    caption.textContent = textEl ? textEl.textContent : "";
    dialog.hidden = false;
  }

  function closeBox() {
    dialog.hidden = true;
    img.removeAttribute("src");
    trigger?.focus({ preventScroll: true });
    trigger = null;
  }

  cards.forEach((card, index) => {
    card.addEventListener("click", () => {
      trigger = card;
      showAt(index);
      (closeBtn || controls[0])?.focus({ preventScroll: true });
    });
  });

  closeBtn?.addEventListener("click", closeBox);
  prevBtn?.addEventListener("click", () => showAt(currentIndex - 1));
  nextBtn?.addEventListener("click", () => showAt(currentIndex + 1));

  dialog.addEventListener("click", (event) => {
    if (event.target === dialog) {
      closeBox();
    }
  });

  document.addEventListener("keydown", (event) => {
    if (dialog.hidden) {
      return;
    }
    if (event.key === "Tab" && controls.length) {
      const first = controls[0];
      const last = controls[controls.length - 1];
      const outside = !controls.includes(document.activeElement);
      if (outside || (event.shiftKey ? document.activeElement === first : document.activeElement === last)) {
        event.preventDefault();
        (event.shiftKey ? last : first).focus();
      }
    } else if (event.key === "Escape") {
      event.preventDefault();
      closeBox();
    } else if (event.key === "ArrowLeft") {
      showAt(currentIndex - 1);
    } else if (event.key === "ArrowRight") {
      showAt(currentIndex + 1);
    }
  });
}
