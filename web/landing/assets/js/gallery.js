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

  let currentIndex = 0;

  function showAt(idx) {
    currentIndex = (idx + cards.length) % cards.length;
    const card = cards[currentIndex];
    img.src = card.dataset.shotSrc || "";
    const textEl = card.querySelector(".shot-caption");
    caption.textContent = textEl ? textEl.textContent : "";
    dialog.hidden = false;
  }

  function closeBox() {
    dialog.hidden = true;
    img.src = "";
  }

  cards.forEach((card, index) => {
    card.addEventListener("click", () => showAt(index));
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
    if (event.key === "Escape") {
      closeBox();
    } else if (event.key === "ArrowLeft") {
      showAt(currentIndex - 1);
    } else if (event.key === "ArrowRight") {
      showAt(currentIndex + 1);
    }
  });
}
