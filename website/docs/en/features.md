---
title: Features
description: "Explore Qiqi desktop pet features: dual-window pet, jelly physics, affection growth, AI chat with memory recall, proactive moments, edge snap, selection translation and web search."
---

# Features

Qiqi is more than an icon — it is a digital life living on your desktop. Here are its core abilities.

<FeatureGrid :features="[
  { emoji: '🪟', title: 'Dual-window Pet', image: '/screens/zhuochong.png', desc: 'A transparent, always-on-top pet window in the corner of your screen, rendering only the character and speech bubbles; a separate settings panel holds all configuration and simply hides instead of quitting.' },
  { emoji: '🍮', title: 'Jelly Physics', desc: 'A purely code-drawn character with a real jelly feel: it squishes on click with damped rebound, breathes while idle, and stretches when dragged — every frame computed by a single render loop.' },
  { emoji: '💗', title: 'Affection Growth', image: '/screens/haogandu.png', desc: 'Four relationship tiers from Stranger to Bond. Daily check-ins, petting and deep conversations quietly bring you closer — expressed through jealousy and affection, never a cold number.' },
  { emoji: '🧠', title: 'AI Chat & Memory Recall', image: '/screens/duihua.png', desc: 'OpenAI-compatible streaming chat rendered typewriter-style, with facts and summaries extracted into a local vector store after each turn. Use the built-in trial quota or bring your own key — two independent credential chains.' },
  { emoji: '⏰', title: 'Proactive Moments', image: '/screens/wurao.png', desc: 'Qiqi reaches out by time windows (e.g. good-morning 08:30–09:30) rather than exact alarms, and senses the foreground process — staying politely silent while you code or game.' },
  { emoji: '🐶', title: 'Switchable Avatars', image: '/screens/xingxiang.png', desc: 'Built-in cat and dog avatars plus custom PNG avatars you can import, rename and delete, all swappable in one click. The name under the preview follows the selected avatar.' },
  { emoji: '🧲', title: 'Edge Snap & Snap Silence', desc: 'Drag to the left or right edge and Qiqi lies down against it — an always-on system behaviour. Snap Silence only stops proactive messages: double-click chat, petting, background diary and affection decay all continue as usual. The reveal ratio is adjustable from 30% to 80% at any time.' },
  { emoji: '📖', title: 'Selection Translation', desc: 'Select text on screen to translate it instantly. Text is read through UI Automation only — never via your clipboard or injected keystrokes. If a selection can’t be read (e.g. in a terminal), no toolbar appears and you get an actionable hint. Translation credentials are built in and independent of chat credentials.' },
  { emoji: '🔍', title: 'Web Search', image: '/screens/llm.png', desc: 'Optionally call web search to enrich real-time answers, keeping Qiqi both personal and up to date.' }
]" />

---

Want to see it yourself? Head to the [download page](./download) and bring it home.
