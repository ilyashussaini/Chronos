# Desktop design and release review

Reviewed the upstream Anti-Vibecoded UI SKILL.md directly before designing. The main workflow is recognition: describe a screen, recognize the preview, then inspect the original. The top command bar keeps capture state and controls visible; chronology uses a contact sheet and search uses horizontal image/excerpt pairs.

Rendered the Chromium workflow at 760×560, 1180×810 and 1440×900 with a real synthetic capture. Inspected the three result views and tested that document width never exceeded viewport width. The scripted workflow exercises idle, blocked protection, disabled consent, active, pause, zero results, focused result, keyboard opening, actual-size viewing and deletion. Linux tests simulate native Windows affinity.

| Skill signals reviewed | Decision in the rendered workspace |
|---|---|
| 1, 2, 20 · gradients, gradient type, grain | Flat charcoal surfaces keep the captured image the strongest visual element. |
| 3, 9, 16, 17 · emoji, badges, punctuation, generic copy | Task headings and live counts replace the old headline flourish, feature boxes and tagline. |
| 4, 18, 19 · font defaults and ornamental pairing | Windows system sans for commands and reading; monospace limited to dates, counts and keys. |
| 5, 6, 11 · card borders, glass and default components | Screenshot edges and date dividers establish grouping. Controls use native select and date behavior. |
| 7, 14 · contrast and hover | Light text on opaque surfaces, solid hover fills and a visible focus outline. Added an inset focus offset on result rows after inspection. |
| 8, 10 · feature boxes and icon repetition | Removed dashboard tiles, sidebar and breadcrumb. Text labels carry navigation. The broken clock dial identifies the application. |
| 12, 13 · scroll animations and pointer effects | Only button color transitions, gated by reduced-motion preferences. |
| 15 · spacing | Search results allocate 43% to the image. The header tightens at narrow widths. Date controls have a larger hit area after review. |

## Repository publication review

Inspected paths and scanned reachable historical blobs for SQLite signatures, common access-token patterns, AWS key IDs and private-key headers. Historical media paths were the synthetic OCR fixture, synthetic search image and application icon. New demo media comes from the synthetic observatory workflow. No archive databases, private captures, model binaries or matched secrets were found in this review. Pattern scanning cannot establish absence of all secrets.

Git commit metadata contains a personal author email as well as a GitHub noreply address. Before changing repository visibility, decide whether that exposure is acceptable and separately review GitHub-hosted issues, PRs, Actions logs and artifacts. No history rewrite or publication was performed.
