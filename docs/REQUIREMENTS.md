# YearCraft — Product Requirements

## 1. Overview
YearCraft is an interactive personal life-planning and productivity platform inspired by `2027 Planner.pdf` and engineered as a full-stack Rust web application.

## 2. Functional Requirements Matrix

| Module | Key Capabilities |
| :--- | :--- |
| **Onboarding & Auth** | Registration, login, logout, Argon2id password hashing, HttpOnly cookie sessions. Collects user name, 2027 word/theme, 3 primary goals, 4 daily habits, 2 favorite colors. No fabricated sample data. |
| **Today** | Time-of-day greeting, daily tasks (create/edit/delete/complete), 4+ daily habits checklist with filter (`All`/`To do`/`Done`), streak counter, 5-option mood picker, personal journal, 8-tap water glass tracker, daily progress, restrained confetti on completion. |
| **Calendar** | Monthly calendar, year navigation, daily/monthly planning, events & task deadlines, mood & habit indicators, editable/removable entries, timezone & leap-year accuracy. |
| **Health** | Water intake, sleep tracking, steps, workouts (Walk, Run, Gym, Yoga, Pilates, Dance, Cycle, Swim, Other + duration), meals & groceries, personal health trends. |
| **Goals** | 3 onboarding goals + additional goals, milestones, +/- progress controls, completion %, target dates, categories, interactive mountain-climbing visualization driven by real progress. |
| **Finances** | Income & expense tracking, monthly budgets, savings goals, categories, spending summaries, interactive savings jar filling with real savings progress, exact `Decimal` arithmetic. |
| **Content** | Content planning, ideas & drafts, publishing calendar, platform categories, status tracking, personal notes. |
| **Vision Board** | Personalized vision boards, secure image uploads, inspirational notes, goal associations, draggable/editable visual layout. |
| **Year in Dots** | 365/366-day interactive dot grid for selected year, mood-based colors, neutral unrecorded days, date tooltip/navigation, monthly summaries, accessible legend. |
| **Monthly Reset** | Guided monthly reflection (achievements, challenges, habit performance, goal progress, financial reflection, lessons, next-month priorities), historical archive. |
| **Settings** | Profile, theme & 2-color gradient customization, light/dark mode, reduced motion, notification/privacy preferences, JSON/CSV data export, session management, account deletion. |

## 3. Non-Functional Requirements
- **Visual Identity:** Fraunces (serif headings), Manrope (body), Doto (big numbers); frosted-glass cards, soft 2-color gradient background, 5 time-of-day scenes.
- **Accessibility:** WCAG AA contrast, keyboard navigation, ARIA labels, `prefers-reduced-motion` support.
- **Security:** User-level data isolation, CSRF protection, CSP, rate limiting, input validation, no secrets in client bundles.
- **Offline Support:** IndexedDB caching and explicit sync for core daily actions.
