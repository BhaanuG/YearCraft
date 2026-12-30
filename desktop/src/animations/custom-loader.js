// Thin Tauri bridge — all pose discovery & state mapping runs in pure Rust (main.rs).
window.YearCraftCustom = {
  async renderInto(svgEl, state) {
    const invoke = window.__TAURI__?.core?.invoke;
    if (!invoke) return false;
    try {
      const url = await invoke("resolve_custom_pose", { state: state || "idle" });
      if (!url) return false;
      svgEl.innerHTML = `<image href="${url}" x="4" y="4" width="72" height="72" preserveAspectRatio="xMidYMid meet" />`;
      svgEl.setAttribute("data-char", "custom");
      return true;
    } catch (_) {
      return false;
    }
  }
};
