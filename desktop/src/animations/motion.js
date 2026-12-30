// YearCraft Companion — Real Desktop Screen Movement Controller
// Moves the actual companion window across the monitor based on each character's signature style.

window.YearCraftMotion = (function () {
  let timer = null;
  let dir = 1; // 1 = moving right, -1 = moving left
  let phase = 0;
  let posX = null;
  let baseY = null;
  let bounds = null;
  let pauseTicks = 0;

  // Per-character desktop screen movement profiles
  const PROFILES = {
    sprout:   { speed: 0.0, hop: 0,  pauseChance: 0.0,  pauseLen: 0,  walk: false },
    tiger:    { speed: 2.2, hop: 2,  pauseChance: 0.0,  pauseLen: 0,  walk: true  }, // continuous horizontal line walk
    rabbit:   { speed: 2.8, hop: 14, pauseChance: 0.03, pauseLen: 36, walk: true  }, // hopping arcs + rests
    lion:     { speed: 1.4, hop: 1,  pauseChance: 0.02, pauseLen: 48, walk: true  }, // regal slow stride + pauses
    elephant: { speed: 0.9, hop: 3,  pauseChance: 0.01, pauseLen: 30, walk: true  }, // steady heavy march
    panda:    { speed: 1.1, hop: 2,  pauseChance: 0.03, pauseLen: 55, walk: true  }, // cozy short wander
    custom:   { speed: 1.9, hop: 6,  pauseChance: 0.015, pauseLen: 32, walk: true } // smooth aerial glide
  };

  async function refreshBounds(invoke) {
    try {
      const b = await invoke("get_monitor_bounds");
      if (Array.isArray(b) && b.length === 4) {
        bounds = { x: b[0], y: b[1], w: b[2], h: b[3] };
      }
      const p = await invoke("get_position");
      if (Array.isArray(p) && p.length === 2) {
        posX = p[0];
        baseY = p[1];
      }
    } catch (_) {}
  }

  function start({ invoke, canMove, getCharacter, stageEl }) {
    stop();
    refreshBounds(invoke);
    timer = setInterval(async () => {
      if (!canMove()) return;
      const char = getCharacter() || "sprout";
      const profile = PROFILES[char] || PROFILES.sprout;
      if (!profile.walk) {
        stageEl.setAttribute("data-dir", "right");
        return;
      }
      if (!bounds || posX === null || baseY === null) {
        await refreshBounds(invoke);
        return;
      }
      if (pauseTicks > 0) {
        pauseTicks -= 1;
        return;
      }
      if (profile.pauseChance > 0 && Math.random() < profile.pauseChance) {
        pauseTicks = profile.pauseLen;
        return;
      }

      const winW = 210;
      const margin = 12;
      const minX = bounds.x + margin;
      const maxX = Math.max(minX, bounds.x + bounds.w - winW - margin);

      posX += dir * profile.speed;
      if (posX >= maxX) {
        posX = maxX;
        dir = -1;
      } else if (posX <= minX) {
        posX = minX;
        dir = 1;
      }

      phase += 0.22;
      const offsetY = profile.hop > 0 ? -Math.abs(Math.sin(phase)) * profile.hop : 0;
      stageEl.setAttribute("data-dir", dir < 0 ? "left" : "right");

      try {
        await invoke("set_position", { x: posX, y: baseY + offsetY });
      } catch (_) {}
    }, 45);
  }

  function syncPosition(invoke) {
    refreshBounds(invoke);
  }

  function stop() {
    if (timer) {
      clearInterval(timer);
      timer = null;
    }
  }

  return { start, stop, syncPosition };
})();
