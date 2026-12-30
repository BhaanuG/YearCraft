// YearCraft Companion — Custom Multi-Pose Asset Loader
// Automatically loads user-supplied .svg/.png poses from ./animations/custom/

window.YearCraftCustom = (function () {
  const BASE = "./animations/custom";
  const POSES = ["idle", "flying", "waving", "eating", "thinking", "running", "celebrating", "playful"];
  const STATE_TO_POSE = {
    idle: "idle",
    sitting: "idle",
    sleeping: "idle",
    walking: "running",
    stretching: "running",
    waving: "waving",
    entering: "flying",
    waking_up: "waving",
    drinking_water: "eating",
    gentle_reminder: "playful",
    mood_check: "thinking",
    thinking: "thinking",
    breathing: "idle",
    eye_rest: "idle",
    celebrating: "celebrating",
    encouragement: "celebrating",
    leaving: "flying"
  };

  let cache = {};
  let probed = false;

  function exists(url) {
    return new Promise((resolve) => {
      const img = new Image();
      img.onload = () => resolve(url);
      img.onerror = () => resolve(null);
      img.src = url;
    });
  }

  async function probeAll() {
    if (probed) return cache;
    probed = true;
    const found = {};
    await Promise.all(
      POSES.map(async (pose) => {
        const svgUrl = await exists(`${BASE}/${pose}.svg`);
        if (svgUrl) { found[pose] = svgUrl; return; }
        const pngUrl = await exists(`${BASE}/${pose}.png`);
        if (pngUrl) found[pose] = pngUrl;
      })
    );
    cache = found;
    return cache;
  }

  function resolvePose(state) {
    const want = STATE_TO_POSE[state] || "idle";
    return cache[want] || cache.idle || Object.values(cache)[0] || null;
  }

  async function renderInto(svgEl, state) {
    await probeAll();
    const url = resolvePose(state);
    if (!url) return false;
    svgEl.innerHTML = `<image href="${url}" x="4" y="4" width="72" height="72" preserveAspectRatio="xMidYMid meet" />`;
    svgEl.setAttribute("data-char", "custom");
    return true;
  }

  function refresh() {
    probed = false;
    cache = {};
    return probeAll();
  }

  return { probeAll, renderInto, resolvePose, refresh, hasAssets: () => Object.keys(cache).length > 0 };
})();
