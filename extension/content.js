// Minimal, privacy-safe Shadow DOM content script.
// Never reads page content, browsing history, credentials, or keystrokes.
(() => {
  if (window.__ycSproutLoaded) return;
  window.__ycSproutLoaded = true;

  let host = null;

  function removeSprout() {
    if (host) {
      host.remove();
      host = null;
    }
  }

  function showSprout(prompt) {
    // Respect fullscreen video/presentation suppression.
    if (document.fullscreenElement) return;
    removeSprout();

    host = document.createElement("div");
    host.id = "yearcraft-sprout-host";
    host.style.cssText = "all:initial;position:fixed;right:20px;bottom:20px;z-index:2147483647;";
    const shadow = host.attachShadow({ mode: "closed" });

    shadow.innerHTML = `
      <style>
        @keyframes float { 0%,100% { transform: translateY(0) rotate(-2deg); } 50% { transform: translateY(-5px) rotate(2deg); } }
        .card {
          font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", sans-serif;
          background: #ffffff;
          color: #1f1f1c;
          border: 1px solid #d4cfc3;
          border-radius: 12px;
          box-shadow: 0 10px 28px rgba(24,24,21,0.16);
          padding: 12px 14px;
          display: flex;
          align-items: center;
          gap: 10px;
          max-width: 310px;
        }
        .mascot { flex-shrink: 0; animation: float 2.8s ease-in-out infinite; }
        .eyebrow { font-size: 10px; font-weight: 700; text-transform: uppercase; letter-spacing: 0.08em; color: #2d5a43; }
        .msg { font-size: 13px; margin: 2px 0 8px; line-height: 1.35; }
        .row { display: flex; gap: 6px; }
        button {
          font: inherit; font-size: 12px; font-weight: 600; cursor: pointer;
          border-radius: 7px; padding: 4px 10px; border: 1px solid #d4cfc3; background: #f7f6f2; color: #1f1f1c;
        }
        .primary { background: #2d5a43; border-color: #2d5a43; color: #fff; }
        @media (prefers-reduced-motion: reduce) { .mascot { animation: none; } }
      </style>
      <div class="card" role="status" aria-live="polite">
        <svg class="mascot" viewBox="0 0 64 64" width="44" height="44" aria-hidden="true">
          <circle cx="32" cy="36" r="19" fill="#2d5a43"/>
          <path d="M32 17 C24 8, 12 12, 16 22 C22 21, 28 20, 32 17 Z" fill="#6da588"/>
          <path d="M32 17 C40 8, 52 12, 48 22 C42 21, 36 20, 32 17 Z" fill="#528c6e"/>
          <circle cx="25" cy="35" r="2.6" fill="#f7f6f2"/>
          <circle cx="39" cy="35" r="2.6" fill="#f7f6f2"/>
          <path d="M27 42 Q32 46 37 42" fill="none" stroke="#f7f6f2" stroke-width="2.4" stroke-linecap="round"/>
        </svg>
        <div>
          <div class="eyebrow">${prompt.title || "Wellness"}</div>
          <div class="msg">${prompt.text || "Time for a gentle break."}</div>
          <div class="row">
            <button class="primary" id="yc-done">Done</button>
            <button id="yc-open">Open Year Craft</button>
            <button id="yc-close">Later</button>
          </div>
        </div>
      </div>
    `;

    shadow.getElementById("yc-done").addEventListener("click", removeSprout);
    shadow.getElementById("yc-close").addEventListener("click", removeSprout);
    shadow.getElementById("yc-open").addEventListener("click", () => {
      window.open("http://127.0.0.1:3000/Health", "_blank", "noopener");
      removeSprout();
    });

    document.documentElement.appendChild(host);
  }

  chrome.runtime.onMessage.addListener((msg) => {
    if (msg && msg.type === "YC_SHOW_SPROUT") {
      showSprout(msg.prompt || {});
    }
  });
})();
