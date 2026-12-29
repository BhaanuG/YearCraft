# YearCraft — Product Requirements & Competitive Benchmarking

## Vision
YearCraft is a **free, non-commercial, privacy-first Personal Life Operating System** built in Rust + Leptos + Axum + PostgreSQL. It helps students, professionals, families, and individuals organize daily work, track long-term goals, build resilient habits, manage finances accurately, and reflect calmly — without subscriptions, ads, or manipulative streak mechanics.

## Benchmarking Takeaways (§2)
| Reference Product | Strongest Pattern Adopted | Friction Avoided |
| :--- | :--- | :--- |
| **Things 3 / Todoist** | Calm list hierarchy, inline checkbox completion, natural-language due dates | Overwhelming nested modals and paid recurring-reminder gates |
| **TickTick / Sunsama** | Daily focus + calendar time-awareness in one workspace | Cluttered multi-pane chrome and guilt-heavy overdue counts |
| **Google Calendar** | Clear month/day agenda with cross-module deadlines | Rigid visual design disconnected from personal goals & habits |
| **Habitify / Finch** | Gentle habit consistency, rest days, encouraging tone | Destructive streak resets and gamified dark patterns |
| **YNAB / Wallet** | Exact decimal ledger, explicit currency codes, savings targets | Silent multi-currency mixing or mandatory paid bank sync |
| **Daylio / Journey** | Annual mood reflection (`Year in Dots`), quiet journal writing | Fragmented private notes isolated from daily context |
| **Obsidian / Notion** | Linked knowledge, clean Markdown-friendly writing | Heavy blank-canvas setup before a user can plan today |

## Core Principles
1. **Free & sustainable:** No paid feature gates, no ads, no mandatory paid AI or weather API keys.
2. **Data honesty:** Every metric, balance, health figure, and weather readout comes from real records. Missing data is shown honestly.
3. **Calm living environment:** Warm Paper & Botanical Ink identity, subtle watercolor landscape backdrop, circadian 6-phase lighting, and optional Open-Meteo weather atmosphere.
4. **Multi-year by design:** All queries and date logic avoid hardcoded years or currencies.
5. **Privacy first:** Argon2id passwords, SHA-256 session tokens, coarsened `0.1°` location coordinates, no location history, no sensitive content in logs.
