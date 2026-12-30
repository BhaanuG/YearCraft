const DEFAULT_STATE = {
  enabled: true,
  intervalMinutes: 30,
  promptIndex: 0
};

const PROMPTS = [
  { kind: "hydration", title: "Hydration", text: "Did you drink a glass of water?" },
  { kind: "stretch", title: "Stretch Break", text: "Stand up and roll your shoulders for 30 seconds." },
  { kind: "eye_rest", title: "Eye Rest (20-20-20)", text: "Look 20 feet away for 20 seconds." },
  { kind: "breathing", title: "Breathing Pause", text: "Inhale 4 seconds, exhale 6 seconds — three times." },
  { kind: "mood", title: "Mood Check-In", text: "How are you feeling right now?" }
];

chrome.runtime.onInstalled.addListener(() => {
  chrome.storage.local.get(DEFAULT_STATE, (prefs) => {
    chrome.storage.local.set(prefs);
    chrome.alarms.create("yc-wellness-tick", { periodInMinutes: prefs.intervalMinutes || 30 });
  });
});

chrome.storage.onChanged.addListener((changes) => {
  if (changes.intervalMinutes) {
    const mins = Math.max(5, Math.min(240, Number(changes.intervalMinutes.newValue) || 30));
    chrome.alarms.create("yc-wellness-tick", { periodInMinutes: mins });
  }
});

chrome.alarms.onAlarm.addListener((alarm) => {
  if (alarm.name !== "yc-wellness-tick") return;
  chrome.storage.local.get(DEFAULT_STATE, (prefs) => {
    if (!prefs.enabled) return;
    chrome.idle.queryState(120, (idleState) => {
      if (idleState === "locked") return;
      const idx = (prefs.promptIndex || 0) % PROMPTS.length;
      const prompt = PROMPTS[idx];
      chrome.storage.local.set({ promptIndex: (idx + 1) % PROMPTS.length });

      chrome.notifications.create({
        type: "basic",
        title: `Year Craft · ${prompt.title}`,
        message: prompt.text
      });

      chrome.tabs.query({ active: true, currentWindow: true }, (tabs) => {
        if (tabs[0] && tabs[0].id) {
          chrome.tabs.sendMessage(tabs[0].id, { type: "YC_SHOW_SPROUT", prompt }).catch(() => {});
        }
      });
    });
  });
});

chrome.runtime.onMessage.addListener((msg, _sender, sendResponse) => {
  if (msg && msg.type === "YC_PREVIEW") {
    const prompt = PROMPTS[0];
    chrome.tabs.query({ active: true, currentWindow: true }, (tabs) => {
      if (tabs[0] && tabs[0].id) {
        chrome.tabs.sendMessage(tabs[0].id, { type: "YC_SHOW_SPROUT", prompt }).catch(() => {});
      }
    });
    sendResponse({ ok: true });
  }
});
