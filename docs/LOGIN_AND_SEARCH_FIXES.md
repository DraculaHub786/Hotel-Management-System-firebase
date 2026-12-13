# Staff & Admin login and phone search: problems and fixes

Reproduced on a fresh clone of `main`, in a real browser, demo mode ON and OFF, desktop (1440) and phone (360 / 393).

## 1. Staff & Admin login
| # | What you saw | Root cause | Fix |
|---|---|---|---|
| 1 | **Clicking "Staff & Admin" did nothing** on a real deployment (demo mode off) | `selectPortal()` was inside the `{% if demo_mode %}` block that hides demo credentials, so with demo mode off it did not exist (`selectPortal is not defined`). My earlier hardening wrapped too much JavaScript. | `selectPortal` is always defined; only the demo credentials (`demoAccounts`, `fillDemo`, password) are demo-only. |
| 2 | A red **"This field is required"** appeared the moment you clicked a tab | The tab click moved focus off the empty email box; `conventions.js` validated every field on blur, even untouched ones. | Fields are validated on blur only after the user has typed in them (submit still checks everything). Tabs also no longer take focus on mouse click. Applies to every form in the app. |
| 3 | Staff tab "not structured": guest accounts listed under Staff, 14 chips wrapping into a block that filled a phone screen | One flat list of chips, never filtered by portal | Heading changes ("Staff sign in."), accounts grouped by department (Front of house / Operations / Management & finance), only the selected portal's accounts shown, collapsed to one line on phones, arrow-key tab navigation, `aria-selected` kept in sync. |
| 4 | "Redeem Invite Token" linked to a hard-coded demo invitation (`/invite/inv_demo_hsk_123`) for everyone | Template constant | Demo link only in demo mode; real deployments show "open the invitation link we emailed you". |
| 5 | Google button 380 px wide, wider than a 360 px phone | Fixed `data-width="380"` | Rendered from JavaScript at the width that fits (200-380 px), re-rendered on resize/tab change. |

## 2. Search on phones (Dining, Spa, Rooms)
| Page | What you saw | Root cause | Fix |
|---|---|---|---|
| **Dining** | A huge empty pill, **362 x 180 px** | My mobile CSS set `flex:1 1 180px`: meant "180 px wide" in a row, but the phone toolbar is a column, so it became 180 px TALL | Rule removed; the search is a full-width 44 px pill |
| **Spa & wellness** | 304 px wide inside a 369 px card, below a 5-row block of filter chips (260 px tall) | Page's own flex layout | Search first, full width; filters on one swipeable row; block is 132 px tall |
| **Rooms** | 44 px input squeezed into a 36 px pill | Touch rule gave every input `min-height:44px` | Pill and input are both 44 px; `.q-search input` no longer imposes its own height |

## Tests
* `python tools/login_search_ui_test.py`: **72 browser checks** (4 login states x 3 screen sizes, demo chips, Google width, keyboard tabs, search sizes at 360/393/412). Run against the old code it fails exactly where you saw problems (`selectPortal` missing, tabs inert, required errors).
* `pytest`: 141 tests, including new ones for the login script in both modes, demo-account grouping, blur validation and the search CSS.
* Found while testing: pytest collected `tools/*_test.py` as tests and one of them exited the whole run silently. `conftest.py` now excludes `tools/`.
