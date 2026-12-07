// OS detection, live release metadata hydration from /downloads.json, and SHA-256 copy controls.

function detectOs() {
  const platform = `${navigator.userAgentData?.platform || ""} ${navigator.platform || ""} ${navigator.userAgent || ""}`.toLowerCase();
  if (platform.includes("win")) {
    return "windows";
  }
  if (platform.includes("linux") && !platform.includes("android")) {
    return "linux";
  }
  return null;
}

function formatMiB(bytes) {
  if (!Number.isFinite(bytes) || bytes <= 0) {
    return "x86_64";
  }
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

function hydrateCard(platform, asset, tag, recommendedOs) {
  const card = document.querySelector(`[data-platform-card="${platform}"]`);
  if (!card || !asset) {
    return;
  }
  const link = card.querySelector("[data-download-link]");
  const sizeEl = card.querySelector("[data-asset-size]");
  const verEl = card.querySelector("[data-asset-version]");
  const shaEl = card.querySelector("[data-sha-value]");
  const recBadge = card.querySelector("[data-recommended-badge]");

  if (link && asset.url) {
    link.href = asset.url;
  }
  if (sizeEl) {
    sizeEl.textContent = formatMiB(asset.bytes);
  }
  if (verEl && tag) {
    verEl.textContent = tag;
  }
  if (shaEl) {
    shaEl.textContent = asset.sha256 || "pending";
  }
  const isRec = recommendedOs === platform;
  card.classList.toggle("is-recommended", isRec);
  if (recBadge) {
    recBadge.hidden = !isRec;
  }
}

// The hero button names the visitor's system once the dictionary and release are known.
function labelPrimaryCta(os, dict) {
  const label = document.querySelector("[data-primary-cta-label]");
  const key = os ? `hero.cta.${os}` : "hero.cta";
  if (label && dict && Object.hasOwn(dict, key)) {
    label.textContent = dict[key];
  }
}

function showVersion(tag) {
  const version = /([0-9]+\.[0-9]+\.[0-9]+(?:\.[0-9]+){0,2})/.exec(tag || "")?.[1];
  if (!version) {
    return;
  }
  document.querySelectorAll("[data-release-version]").forEach((el) => {
    el.textContent = `v${version}`;
  });
}

export async function initDownloads() {
  const os = detectOs();
  window.addEventListener("tbg:lang-changed", (event) => labelPrimaryCta(os, event.detail?.dict));
  try {
    const response = await fetch("/downloads.json", { cache: "no-cache" });
    if (response.ok) {
      const release = await response.json();
      showVersion(release.tag);
      for (const platform of ["linux", "windows"]) {
        hydrateCard(platform, release[platform]?.assets?.[0], release.tag, os);
      }
      for (const link of document.querySelectorAll("[data-all-releases-link]")) {
        if (release.releaseUrl) link.href = release.releaseUrl;
      }
    }
  } catch {
    // The static download buttons also work when metadata cannot be fetched.
  }

  document.querySelectorAll("[data-copy-sha]").forEach((btn) => {
    btn.addEventListener("click", async () => {
      const target = btn.closest(".sha-box")?.querySelector("[data-sha-value]")?.textContent?.trim();
      if (!target || target === "pending") {
        return;
      }
      try {
        await navigator.clipboard.writeText(target);
        const orig = btn.textContent;
        btn.dataset.copiedActive = "1";
        btn.textContent = btn.dataset.copiedLabel || "✓";
        setTimeout(() => {
          btn.textContent = orig;
          delete btn.dataset.copiedActive;
        }, 1800);
      } catch {
        // Clipboard permission denied.
      }
    });
  });
}
