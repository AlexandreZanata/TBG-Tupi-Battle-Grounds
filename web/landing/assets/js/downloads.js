// OS detection, live release metadata hydration from /downloads.json, and SHA-256 copy controls.

const FALLBACK_RELEASES = {
  version: "0.2.1",
  tag: "origins-v0.2.1",
  releaseUrl: "https://github.com/AlexandreZanata/TBG-Tupi-Battle-Grounds/releases/tag/origins-v0.2.1",
  linux: {
    url: "https://github.com/AlexandreZanata/TBG-Tupi-Battle-Grounds/releases/download/origins-v0.2.1/tbg-origins-0.2.1-linux-x86_64.tar.gz",
    name: "tbg-origins-0.2.1-linux-x86_64.tar.gz",
    bytes: 111034187,
    sha256: "a721957d8788494979b041de54ffcda8302285ef3cc529983f3cc5e172699619",
  },
  windows: {
    url: "https://github.com/AlexandreZanata/TBG-Tupi-Battle-Grounds/releases/download/origins-v0.2.1/tbg-origins-0.2.1-windows-x86_64.zip",
    name: "tbg-origins-0.2.1-windows-x86_64.zip",
    bytes: 109030670,
    sha256: "bcd3e1f91ecdc403e0a0f716726ed54fb2d7a3c496826911c1c300e8b58fe43c",
  },
};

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
  if (verEl) {
    verEl.textContent = tag || asset.version || "origins-v0.2.1";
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

export async function initDownloads() {
  let payload = FALLBACK_RELEASES;
  try {
    const resp = await fetch("/downloads.json", { cache: "no-cache" });
    if (resp.ok) {
      const data = await resp.json();
      payload = {
        version: data.linux?.version || FALLBACK_RELEASES.version,
        tag: data.linux?.tag || data.windows?.tag || FALLBACK_RELEASES.tag,
        releaseUrl: data.releaseUrl || FALLBACK_RELEASES.releaseUrl,
        linux: data.linux?.assets?.[0] || FALLBACK_RELEASES.linux,
        windows: data.windows?.assets?.[0] || FALLBACK_RELEASES.windows,
      };
    }
  } catch {
    // Keep FALLBACK_RELEASES if offline/local preview.
  }

  const os = detectOs();
  hydrateCard("linux", payload.linux, payload.tag, os);
  hydrateCard("windows", payload.windows, payload.tag, os);

  const primaryCta = document.querySelector("[data-primary-release-cta]");
  if (primaryCta && os && payload[os]?.url) {
    primaryCta.href = "#downloads";
  }
  const releaseNotesLink = document.querySelector("[data-all-releases-link]");
  if (releaseNotesLink && payload.releaseUrl) {
    releaseNotesLink.href = payload.releaseUrl;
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
