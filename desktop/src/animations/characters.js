// YearCraft Companion — Full-Body Articulated SVG Character Library
// Lives exclusively in desktop/src/animations/ for clean separation and reuse.

window.YearCraftCharacters = (function () {
  const CHAR_ORDER = ["sprout", "rabbit", "lion", "tiger", "elephant", "panda", "custom"];

  function accessories() {
    return `
      <g class="acc-layer acc-drop" fill="#7fc1df">
        <path d="M68 18 C64 24, 64 29, 68 29 C72 29, 72 24, 68 18 Z" />
      </g>
      <g class="acc-layer acc-zzz" fill="#5b7a6b" font-size="9" font-weight="700" font-family="Segoe UI, sans-serif">
        <text x="64" y="22">z</text><text x="70" y="14" font-size="7">z</text>
      </g>
      <g class="acc-layer acc-spark" stroke="#d8a84e" stroke-width="1.8" stroke-linecap="round">
        <path d="M12 18 v6 M9 21 h6" /><path d="M70 16 v6 M67 19 h6" />
      </g>`;
  }

  function render(svgEl, name, state = "idle") {
    if (name === "custom" && window.YearCraftCustom) {
      svgEl.setAttribute("data-char", "custom");
      window.YearCraftCustom.renderInto(svgEl, state).then((ok) => {
        if (!ok) render(svgEl, "sprout", state);
      });
      return;
    }
    const char = CHAR_ORDER.includes(name) ? name : "sprout";
    svgEl.setAttribute("data-char", char);

    if (char === "tiger") {
      // Full-body side-view prowling tiger with 4 alternating striped legs & swaying tail
      svgEl.innerHTML = `
        <ellipse class="ground-shadow" cx="40" cy="69" rx="24" ry="4" fill="#18261f" />
        <g class="tail-sway" style="transform-origin:20px 44px">
          <path d="M21 44 C10 42, 6 33, 10 26" fill="none" stroke="#e58e3b" stroke-width="4.2" stroke-linecap="round" />
          <path d="M10 28 l3 2 M9 34 l4 1 M14 40 l2 -3" stroke="#2d2017" stroke-width="1.6" stroke-linecap="round" />
        </g>
        <!-- Back legs (behind body) -->
        <g class="leg-bl" style="transform-origin:26px 50px">
          <path d="M26 50 L24 65 L28 65" fill="none" stroke="#c8742b" stroke-width="5.2" stroke-linecap="round" stroke-linejoin="round" />
          <path d="M24 56 l3 0 M23 61 l3 0" stroke="#2d2017" stroke-width="1.3" />
        </g>
        <g class="leg-fl" style="transform-origin:49px 50px">
          <path d="M49 50 L50 65 L54 65" fill="none" stroke="#c8742b" stroke-width="5" stroke-linecap="round" stroke-linejoin="round" />
          <path d="M49 56 l3 0 M50 61 l3 0" stroke="#2d2017" stroke-width="1.3" />
        </g>
        <!-- Torso -->
        <ellipse cx="38" cy="46" rx="19" ry="10.5" fill="#e58e3b" />
        <path d="M27 38 l2 6 M34 36 l1 7 M41 36 l1 7 M47 38 l-1 6" stroke="#2d2017" stroke-width="2" stroke-linecap="round" />
        <ellipse cx="38" cy="52" rx="13" ry="4" fill="#f7dec0" opacity="0.8" />
        <!-- Front/near legs -->
        <g class="leg-br" style="transform-origin:29px 51px">
          <path d="M29 51 L28 66 L32 66" fill="none" stroke="#e58e3b" stroke-width="5.5" stroke-linecap="round" stroke-linejoin="round" />
          <path d="M27 57 l4 0 M27 62 l4 0" stroke="#2d2017" stroke-width="1.4" />
        </g>
        <g class="leg-fr" style="transform-origin:51px 51px">
          <path d="M51 51 L52 66 L56 66" fill="none" stroke="#e58e3b" stroke-width="5.2" stroke-linecap="round" stroke-linejoin="round" />
          <path d="M50 57 l4 0 M51 62 l4 0" stroke="#2d2017" stroke-width="1.4" />
        </g>
        <!-- Head -->
        <g class="head-bob" style="transform-origin:56px 40px">
          <circle cx="53" cy="27" r="4.5" fill="#e58e3b" /><circle cx="53" cy="27" r="2.2" fill="#f8d8b6" />
          <circle cx="64" cy="27" r="4.5" fill="#e58e3b" /><circle cx="64" cy="27" r="2.2" fill="#f8d8b6" />
          <ellipse cx="60" cy="37" rx="12" ry="10.5" fill="#e58e3b" />
          <path d="M57 29 L60 33 L63 29" stroke="#2d2017" stroke-width="1.6" fill="none" stroke-linecap="round" />
          <ellipse cx="67" cy="40" rx="5.5" ry="4" fill="#fbf0e2" />
          <path d="M68 38 L72 39 L69 41 Z" fill="#2d2017" />
          <g class="eyes-blink" style="transform-origin:62px 35px">
            <circle cx="63" cy="35" r="2.1" fill="#2d2017" />
            <circle cx="63.7" cy="34.3" r="0.7" fill="#fff" />
          </g>
          <path d="M52 36 l4 1 M52 40 l4 0" stroke="#2d2017" stroke-width="1.5" stroke-linecap="round" />
        </g>
        ${accessories()}`;
    } else if (char === "lion") {
      // Full-body regal lion with layered mane, 4 striding legs & tufted tail
      svgEl.innerHTML = `
        <ellipse class="ground-shadow" cx="40" cy="69" rx="23" ry="4" fill="#18261f" />
        <g class="tail-sway" style="transform-origin:19px 44px">
          <path d="M20 44 C11 43, 8 36, 12 31" fill="none" stroke="#d89d54" stroke-width="3.2" stroke-linecap="round" />
          <ellipse cx="12" cy="29.5" rx="4" ry="3.2" fill="#8f4e22" />
        </g>
        <g class="leg-bl" style="transform-origin:25px 50px"><path d="M25 50 L24 65 L28 65" fill="none" stroke="#c38740" stroke-width="5.2" stroke-linecap="round" stroke-linejoin="round" /></g>
        <g class="leg-fl" style="transform-origin:46px 50px"><path d="M46 50 L47 65 L51 65" fill="none" stroke="#c38740" stroke-width="5.2" stroke-linecap="round" stroke-linejoin="round" /></g>
        <ellipse cx="36" cy="46" rx="18" ry="11" fill="#e5b162" />
        <g class="leg-br" style="transform-origin:29px 51px"><path d="M29 51 L28 66 L32 66" fill="none" stroke="#e5b162" stroke-width="5.5" stroke-linecap="round" stroke-linejoin="round" /></g>
        <g class="leg-fr" style="transform-origin:49px 51px"><path d="M49 51 L50 66 L54 66" fill="none" stroke="#e5b162" stroke-width="5.5" stroke-linecap="round" stroke-linejoin="round" /></g>
        <g class="head-bob" style="transform-origin:55px 37px">
          <circle cx="56" cy="36" r="15.5" fill="#9c5624" />
          <circle cx="56" cy="36" r="13.5" fill="#b86b2e" />
          <circle cx="49" cy="24" r="4" fill="#d89d54" />
          <circle cx="64" cy="24" r="4" fill="#d89d54" />
          <ellipse cx="58" cy="36" rx="10.5" ry="9.5" fill="#e5b162" />
          <ellipse cx="64" cy="39" rx="5" ry="3.8" fill="#f7dec0" />
          <path d="M65 37 L69 38.2 L66 40.2 Z" fill="#5e3922" />
          <g class="eyes-blink" style="transform-origin:61px 34px">
            <circle cx="61" cy="34" r="2.1" fill="#2d2017" />
            <circle cx="61.7" cy="33.3" r="0.7" fill="#fff" />
          </g>
        </g>
        ${accessories()}`;
    } else if (char === "elephant") {
      // Full-body baby elephant with sturdy stomping legs, flapping ear & swinging trunk
      svgEl.innerHTML = `
        <ellipse class="ground-shadow" cx="40" cy="69" rx="23" ry="4.5" fill="#18261f" />
        <g class="tail-sway" style="transform-origin:17px 46px">
          <path d="M18 46 Q11 50 13 58" fill="none" stroke="#7d90a3" stroke-width="2.4" stroke-linecap="round" />
        </g>
        <g class="leg-bl" style="transform-origin:24px 51px"><rect x="20" y="51" width="8.5" height="15" rx="4" fill="#8195a8" /></g>
        <g class="leg-fl" style="transform-origin:43px 51px"><rect x="39" y="51" width="8.5" height="15" rx="4" fill="#8195a8" /></g>
        <ellipse cx="36" cy="44" rx="20" ry="14" fill="#9fb2c4" />
        <g class="leg-br" style="transform-origin:29px 52px"><rect x="25" y="52" width="9" height="15" rx="4.2" fill="#9fb2c4" /></g>
        <g class="leg-fr" style="transform-origin:48px 52px"><rect x="44" y="52" width="9" height="15" rx="4.2" fill="#9fb2c4" /></g>
        <g class="head-bob" style="transform-origin:56px 39px">
          <circle cx="57" cy="38" r="12.5" fill="#9fb2c4" />
          <g class="trunk-sway" style="transform-origin:66px 40px">
            <path d="M66 40 Q74 52 67 60" fill="none" stroke="#8fa4b8" stroke-width="6.5" stroke-linecap="round" />
            <path d="M66 40 Q74 52 67 60" fill="none" stroke="#b6c6d6" stroke-width="1.6" stroke-linecap="round" opacity="0.6" />
          </g>
          <g class="ear-l" style="transform-origin:52px 35px">
            <ellipse cx="48" cy="37" rx="8.5" ry="11" fill="#8599ad" />
            <ellipse cx="48" cy="37" rx="5" ry="7" fill="#d9b4b4" opacity="0.55" />
          </g>
          <g class="eyes-blink" style="transform-origin:61px 35px">
            <circle cx="61.5" cy="35" r="2.1" fill="#23303d" />
            <circle cx="62.2" cy="34.3" r="0.7" fill="#fff" />
          </g>
          <path d="M63 44 Q66 47 68 45" fill="none" stroke="#f8f6f1" stroke-width="2" stroke-linecap="round" />
        </g>
        ${accessories()}`;
    } else if (char === "rabbit") {
      // Full-body side-view hopping rabbit with twitching tall ears, cotton tail & kicking hind leg
      svgEl.innerHTML = `
        <ellipse class="ground-shadow" cx="40" cy="68" rx="18" ry="3.8" fill="#18261f" />
        <g class="tail-sway" style="transform-origin:22px 50px"><circle cx="21" cy="51" r="5" fill="#fffdf9" stroke="#cfc6b7" stroke-width="1" /></g>
        <g class="leg-bl" style="transform-origin:30px 54px">
          <ellipse cx="32" cy="57" rx="10" ry="6" transform="rotate(-12 32 57)" fill="#f3eee6" stroke="#c9bfb0" stroke-width="1" />
          <ellipse cx="36" cy="63" rx="8" ry="3.2" fill="#e9e2d7" stroke="#c9bfb0" stroke-width="1" />
        </g>
        <ellipse cx="38" cy="49" rx="14" ry="11" fill="#f5f0e8" stroke="#c9bfb0" stroke-width="1.1" />
        <g class="leg-fr" style="transform-origin:47px 54px">
          <path d="M47 54 L50 64 L54 64" fill="none" stroke="#ebe4d9" stroke-width="4.5" stroke-linecap="round" stroke-linejoin="round" />
        </g>
        <g class="head-bob" style="transform-origin:50px 36px">
          <g class="ear-l" style="transform-origin:45px 27px">
            <ellipse cx="42" cy="17" rx="4.2" ry="12" transform="rotate(-22 42 17)" fill="#f5f0e8" stroke="#c9bfb0" stroke-width="1" />
            <ellipse cx="42" cy="18" rx="2.1" ry="8" transform="rotate(-22 42 18)" fill="#e7b6ae" />
          </g>
          <g class="ear-r" style="transform-origin:51px 27px">
            <ellipse cx="49" cy="16" rx="4.2" ry="12" transform="rotate(-10 49 16)" fill="#f5f0e8" stroke="#c9bfb0" stroke-width="1" />
            <ellipse cx="49" cy="17" rx="2.1" ry="8" transform="rotate(-10 49 17)" fill="#e7b6ae" />
          </g>
          <ellipse cx="52" cy="36" rx="10.5" ry="9.5" fill="#f5f0e8" stroke="#c9bfb0" stroke-width="1.1" />
          <ellipse cx="62" cy="37" rx="2" ry="1.6" fill="#d98c84" />
          <ellipse cx="54" cy="40" rx="2.6" ry="1.5" fill="#e59a8a" opacity="0.45" />
          <g class="eyes-blink" style="transform-origin:55px 34px">
            <circle cx="55" cy="34" r="2.1" fill="#2b2926" />
            <circle cx="55.7" cy="33.3" r="0.7" fill="#fff" />
          </g>
        </g>
        ${accessories()}`;
    } else if (char === "panda") {
      // Full-body waddling panda with charcoal paws, eye patch & cozy round belly
      svgEl.innerHTML = `
        <ellipse class="ground-shadow" cx="40" cy="69" rx="20" ry="4" fill="#18261f" />
        <g class="leg-bl" style="transform-origin:27px 53px"><rect x="23" y="53" width="8.5" height="13.5" rx="4.2" fill="#252729" /></g>
        <g class="leg-fl" style="transform-origin:45px 53px"><rect x="41" y="53" width="8.5" height="13.5" rx="4.2" fill="#252729" /></g>
        <ellipse cx="38" cy="47" rx="17.5" ry="12.5" fill="#f7f5f0" stroke="#d5cfc3" stroke-width="1.1" />
        <ellipse cx="47" cy="44" rx="7" ry="10.5" transform="rotate(-14 47 44)" fill="#2c2e30" opacity="0.92" />
        <g class="leg-br" style="transform-origin:31px 54px"><rect x="27" y="54" width="8.5" height="13" rx="4.2" fill="#2c2e30" /></g>
        <g class="leg-fr" style="transform-origin:49px 54px"><rect x="45" y="54" width="8.5" height="13" rx="4.2" fill="#2c2e30" /></g>
        <g class="head-bob" style="transform-origin:55px 35px">
          <circle cx="48" cy="24" r="5" fill="#2c2e30" />
          <circle cx="62" cy="24" r="5" fill="#2c2e30" />
          <ellipse cx="55" cy="34" rx="11.5" ry="10.5" fill="#f7f5f0" stroke="#d5cfc3" stroke-width="1.1" />
          <ellipse cx="59" cy="33" rx="4.6" ry="3.8" transform="rotate(14 59 33)" fill="#2c2e30" />
          <ellipse cx="66" cy="36.5" rx="2.2" ry="1.6" fill="#2c2e30" />
          <g class="eyes-blink" style="transform-origin:60px 33px">
            <circle cx="60" cy="33" r="1.8" fill="#f7f5f0" />
            <circle cx="60.4" cy="32.7" r="0.8" fill="#2c2e30" />
          </g>
        </g>
        ${accessories()}`;
    } else {
      // Original botanical Sprout (full cozy desk buddy with tiny feet & veined leaves)
      svgEl.innerHTML = `
        <defs>
          <radialGradient id="sproutBody" cx="35%" cy="32%" r="70%">
            <stop offset="0%" stop-color="#3f7759" /><stop offset="68%" stop-color="#2d5a43" /><stop offset="100%" stop-color="#204231" />
          </radialGradient>
          <linearGradient id="leafLight" x1="0" y1="0" x2="1" y2="1">
            <stop offset="0%" stop-color="#86bf9e" /><stop offset="100%" stop-color="#538f6f" />
          </linearGradient>
        </defs>
        <ellipse class="ground-shadow" cx="40" cy="71" rx="18" ry="4.2" fill="#18261f" />
        <circle class="acc-layer acc-halo" cx="40" cy="45" r="29" fill="none" stroke="#86bf9e" stroke-width="2" />
        <path d="M40 28 Q40 22 40 19" stroke="#42775b" stroke-width="2.6" stroke-linecap="round" fill="none" />
        <g class="leaf-l"><path d="M40 25 C28 12, 14 17, 20 29 C28 29, 35 27, 40 25 Z" fill="url(#leafLight)" /><path d="M38 24 C31 21, 26 22, 23 25" stroke="#2d5a43" stroke-width="1" stroke-linecap="round" opacity="0.45" fill="none" /></g>
        <g class="leaf-r"><path d="M40 25 C52 12, 66 17, 60 29 C52 29, 45 27, 40 25 Z" fill="#528c6e" /><path d="M42 24 C49 21, 54 22, 57 25" stroke="#204231" stroke-width="1" stroke-linecap="round" opacity="0.4" fill="none" /></g>
        <ellipse cx="32" cy="66" rx="4.5" ry="2.8" fill="#204231" />
        <ellipse cx="48" cy="66" rx="4.5" ry="2.8" fill="#204231" />
        <ellipse cx="40" cy="46" rx="22" ry="21" fill="url(#sproutBody)" />
        <ellipse cx="26.5" cy="49" rx="3.4" ry="2" fill="#e59a8a" opacity="0.42" />
        <ellipse cx="53.5" cy="49" rx="3.4" ry="2" fill="#e59a8a" opacity="0.42" />
        <g class="eyes-blink" style="transform-origin:40px 44px">
          <circle cx="32" cy="44" r="3" fill="#f8f6f1" />
          <circle cx="48" cy="44" r="3" fill="#f8f6f1" />
          <circle cx="32.9" cy="43.1" r="1.1" fill="#204231" />
          <circle cx="48.9" cy="43.1" r="1.1" fill="#204231" />
        </g>
        <path d="M34 51.5 Q40 55.8 46 51.5" fill="none" stroke="#f8f6f1" stroke-width="2.3" stroke-linecap="round" />
        ${accessories()}`;
    }
  }

  return { CHAR_ORDER, render };
})();
