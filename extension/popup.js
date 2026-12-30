const enabledEl = document.getElementById("enabled");
const intervalEl = document.getElementById("interval");

chrome.storage.local.get({ enabled: true, intervalMinutes: 30 }, (prefs) => {
  enabledEl.checked = prefs.enabled !== false;
  intervalEl.value = String(prefs.intervalMinutes || 30);
});

enabledEl.addEventListener("change", () => {
  chrome.storage.local.set({ enabled: enabledEl.checked });
});

intervalEl.addEventListener("change", () => {
  chrome.storage.local.set({ intervalMinutes: Number(intervalEl.value) });
});

document.getElementById("preview").addEventListener("click", () => {
  chrome.runtime.sendMessage({ type: "YC_PREVIEW" });
  window.close();
});

document.getElementById("open-app").addEventListener("click", () => {
  chrome.tabs.create({ url: "http://127.0.0.1:3000/Health" });
});
