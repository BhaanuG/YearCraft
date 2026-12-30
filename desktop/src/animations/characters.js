// YearCraft Companion — Handcrafted Original SVG Character Library
// Stored separately in desktop/src/animations/ for clean maintenance and reuse.

window.YearCraftCharacters = (function () {
  const CHAR_ORDER = ["sprout", "rabbit", "lion", "tiger", "elephant", "panda"];

  const SHARED_BASE = `
    <ellipse class="ground-shadow" cx="40" cy="71" rx="18" ry="4.5" fill="#18261f" />
    <circle class="acc-layer acc-halo" cx="40" cy="45" r="29" fill="none" stroke="#86bf9e" stroke-width="2" />`;

  function faceLayers(ink = "#f8f6f1", pupil = "#204231", mouth = "#f8f6f1") {
    return `
      <g class="face-layer face-normal">
        <g class="eyes-blink">
          <circle cx="32" cy="44" r="3" fill="${ink}" />
          <circle cx="48" cy="44" r="3" fill="${ink}" />
          <circle cx="32.9" cy="43.1" r="1.1" fill="${pupil}" />
          <circle cx="48.9" cy="43.1" r="1.1" fill="${pupil}" />
        </g>
        <path d="M34 51.5 Q40 55.8 46 51.5" fill="none" stroke="${mouth}" stroke-width="2.3" stroke-linecap="round" />
      </g>
      <g class="face-layer face-sleep">
        <path d="M28.5 44 Q32 47 35.5 44" fill="none" stroke="${mouth}" stroke-width="2.2" stroke-linecap="round" />
        <path d="M44.5 44 Q48 47 51.5 44" fill="none" stroke="${mouth}" stroke-width="2.2" stroke-linecap="round" />
        <path d="M36 52 Q40 54 44 52" fill="none" stroke="${mouth}" stroke-width="2" stroke-linecap="round" />
      </g>
      <g class="face-layer face-happy">
        <path d="M28.5 45 Q32 40.5 35.5 45" fill="none" stroke="${mouth}" stroke-width="2.3" stroke-linecap="round" />
        <path d="M44.5 45 Q48 40.5 51.5 45" fill="none" stroke="${mouth}" stroke-width="2.3" stroke-linecap="round" />
        <path d="M33 50.5 Q40 57.5 47 50.5" fill="none" stroke="${mouth}" stroke-width="2.4" stroke-linecap="round" />
      </g>
      <g class="face-layer face-sip">
        <circle cx="32" cy="44" r="2.8" fill="${ink}" />
        <circle cx="48" cy="44" r="2.8" fill="${ink}" />
        <circle cx="40" cy="52.5" r="2.3" fill="${mouth}" />
      </g>
      <g class="acc-layer acc-drop" fill="#7fc1df"><path d="M62 28 C58 34, 58 39, 62 39 C66 39, 66 34, 62 28 Z" /></g>
      <g class="acc-layer acc-zzz" fill="#5b7a6b" font-size="9" font-weight="700" font-family="Segoe UI, sans-serif">
        <text x="58" y="30">z</text><text x="64" y="22" font-size="7">z</text>
      </g>
      <g class="acc-layer acc-spark" stroke="#d8a84e" stroke-width="1.8" stroke-linecap="round">
        <path d="M14 26 v6 M11 29 h6" /><path d="M66 24 v6 M63 27 h6" />
      </g>`;
  }

  function render(svgEl, name) {
    svgEl.setAttribute("data-char", name || "sprout");
    if (name === "rabbit") {
      svgEl.innerHTML = `${SHARED_BASE}
        <g class="ear-l"><ellipse cx="29" cy="18" rx="6" ry="15" transform="rotate(-10 29 18)" fill="#f3eee6" stroke="#c9bfb0" stroke-width="1.2" /><ellipse cx="29" cy="19" rx="3" ry="10" transform="rotate(-10 29 19)" fill="#e7b6ae" /></g>
        <g class="ear-r"><ellipse cx="51" cy="18" rx="6" ry="15" transform="rotate(10 51 18)" fill="#f3eee6" stroke="#c9bfb0" stroke-width="1.2" /><ellipse cx="51" cy="19" rx="3" ry="10" transform="rotate(10 51 19)" fill="#e7b6ae" /></g>
        <ellipse cx="40" cy="47" rx="22" ry="20" fill="#f5f0e8" stroke="#c9bfb0" stroke-width="1.2" />
        <ellipse cx="26.5" cy="49" rx="3.4" ry="2" fill="#e59a8a" opacity="0.45" />
        <ellipse cx="53.5" cy="49" rx="3.4" ry="2" fill="#e59a8a" opacity="0.45" />
        <ellipse cx="40" cy="48.5" rx="2.6" ry="1.8" fill="#d98c84" />
        ${faceLayers("#2b2926", "#f5f0e8", "#2b2926")}`;
    } else if (name === "lion") {
      svgEl.innerHTML = `${SHARED_BASE}
        <circle cx="40" cy="44" r="26" fill="#a8642d" />
        <circle cx="40" cy="44" r="23" fill="#be7436" />
        <g class="ear-l"><circle cx="22" cy="28" r="6" fill="#d89d54" /><circle cx="22" cy="28" r="3" fill="#f0c78b" /></g>
        <g class="ear-r"><circle cx="58" cy="28" r="6" fill="#d89d54" /><circle cx="58" cy="28" r="3" fill="#f0c78b" /></g>
        <ellipse cx="40" cy="46" rx="19.5" ry="18.5" fill="#e5b162" />
        <ellipse cx="40" cy="51.5" rx="7.5" ry="5" fill="#f7dec0" />
        <path d="M37 48.5 Q40 46.8 43 48.5 Q40 52 37 48.5 Z" fill="#5e3922" />
        ${faceLayers("#2d2017", "#f7dec0", "#3a2518")}`;
    } else if (name === "tiger") {
      svgEl.innerHTML = `${SHARED_BASE}
        <g class="ear-l"><circle cx="21" cy="28" r="6.5" fill="#df8838" /><circle cx="21" cy="28" r="3.2" fill="#f8d8b6" /></g>
        <g class="ear-r"><circle cx="59" cy="28" r="6.5" fill="#df8838" /><circle cx="59" cy="28" r="3.2" fill="#f8d8b6" /></g>
        <ellipse cx="40" cy="46" rx="22" ry="20.5" fill="#e58e3b" />
        <path d="M35 28 L40 34 L45 28" stroke="#362820" stroke-width="2.4" stroke-linecap="round" fill="none" />
        <path d="M20 43 L27 45 M20 49 L27 48 M60 43 L53 45 M60 49 L53 48" stroke="#362820" stroke-width="2.2" stroke-linecap="round" />
        <ellipse cx="40" cy="52" rx="8.5" ry="5.5" fill="#fbf0e2" />
        <path d="M37 48.5 Q40 46.5 43 48.5 Q40 52 37 48.5 Z" fill="#3a2820" />
        ${faceLayers("#2d2017", "#fbf0e2", "#3a2820")}`;
    } else if (name === "elephant") {
      svgEl.innerHTML = `${SHARED_BASE}
        <g class="ear-l"><ellipse cx="16" cy="44" rx="11" ry="14" fill="#889bae" /><ellipse cx="17" cy="44" rx="6.5" ry="9" fill="#d9b4b4" opacity="0.55" /></g>
        <g class="ear-r"><ellipse cx="64" cy="44" rx="11" ry="14" fill="#889bae" /><ellipse cx="63" cy="44" rx="6.5" ry="9" fill="#d9b4b4" opacity="0.55" /></g>
        <ellipse cx="40" cy="45" rx="21" ry="20" fill="#9fb2c4" />
        <ellipse cx="26.5" cy="49" rx="3.2" ry="1.9" fill="#e59a8a" opacity="0.4" />
        <ellipse cx="53.5" cy="49" rx="3.2" ry="1.9" fill="#e59a8a" opacity="0.4" />
        <g class="trunk-sway"><path d="M36 49 Q40 62 46 57" stroke="#8599ac" stroke-width="7.5" stroke-linecap="round" fill="none" /><path d="M36 49 Q40 62 46 57" stroke="#a8bad0" stroke-width="2" stroke-linecap="round" fill="none" opacity="0.6" /></g>
        ${faceLayers("#23303d", "#f8f6f1", "#23303d")}`;
    } else if (name === "panda") {
      svgEl.innerHTML = `${SHARED_BASE}
        <g class="ear-l"><circle cx="22" cy="27" r="7" fill="#2c2e30" /></g>
        <g class="ear-r"><circle cx="58" cy="27" r="7" fill="#2c2e30" /></g>
        <ellipse cx="40" cy="46" rx="22" ry="20.5" fill="#f7f5f0" stroke="#d5cfc3" stroke-width="1.2" />
        <ellipse cx="31.5" cy="44" rx="6.2" ry="5.2" transform="rotate(-12 31.5 44)" fill="#2c2e30" />
        <ellipse cx="48.5" cy="44" rx="6.2" ry="5.2" transform="rotate(12 48.5 44)" fill="#2c2e30" />
        <ellipse cx="25" cy="51" rx="3.2" ry="1.9" fill="#e59a8a" opacity="0.45" />
        <ellipse cx="55" cy="51" rx="3.2" ry="1.9" fill="#e59a8a" opacity="0.45" />
        <ellipse cx="40" cy="49.5" rx="2.8" ry="1.9" fill="#2c2e30" />
        ${faceLayers("#f7f5f0", "#2c2e30", "#2c2e30")}`;
    } else {
      // Original botanical Sprout
      svgEl.innerHTML = `${SHARED_BASE}
        <defs>
          <radialGradient id="sproutBody" cx="35%" cy="32%" r="70%">
            <stop offset="0%" stop-color="#3f7759" /><stop offset="68%" stop-color="#2d5a43" /><stop offset="100%" stop-color="#204231" />
          </radialGradient>
          <linearGradient id="leafLight" x1="0" y1="0" x2="1" y2="1">
            <stop offset="0%" stop-color="#86bf9e" /><stop offset="100%" stop-color="#538f6f" />
          </linearGradient>
        </defs>
        <path d="M40 28 Q40 22 40 20" stroke="#42775b" stroke-width="2.6" stroke-linecap="round" fill="none" />
        <g class="leaf-l"><path d="M40 25 C28 12, 14 17, 20 29 C28 29, 35 27, 40 25 Z" fill="url(#leafLight)" /><path d="M38 24 C31 21, 26 22, 23 25" stroke="#2d5a43" stroke-width="1" stroke-linecap="round" opacity="0.45" fill="none" /></g>
        <g class="leaf-r"><path d="M40 25 C52 12, 66 17, 60 29 C52 29, 45 27, 40 25 Z" fill="#528c6e" /><path d="M42 24 C49 21, 54 22, 57 25" stroke="#204231" stroke-width="1" stroke-linecap="round" opacity="0.4" fill="none" /></g>
        <ellipse cx="40" cy="46" rx="22" ry="21" fill="url(#sproutBody)" />
        <ellipse cx="26.5" cy="49" rx="3.4" ry="2" fill="#e59a8a" opacity="0.42" />
        <ellipse cx="53.5" cy="49" rx="3.4" ry="2" fill="#e59a8a" opacity="0.42" />
        ${faceLayers("#f8f6f1", "#204231", "#f8f6f1")}`;
    }
  }

  return { CHAR_ORDER, render };
})();
