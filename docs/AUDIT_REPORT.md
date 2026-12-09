# Full-app audit: problems found and fixes

Method: ran the app in a sandbox (in-memory demo database), exercised **every route as anonymous and as each of the 20 roles** (3,822 requests, `tools/audit_app.py`), tested all write routes without logging in, probed payment, order, newsletter and concierge logic by hand, ran a browser crawl of 66 pages, and read the code behind each finding. Every fix has a regression test (`test_demo_mode_security.py`, `test_audit_fixes.py`).

## Before / after
| Measure | Before | After |
|---|---|---|
| Startup time (demo/dev) | **53.1 s** (would be killed by gunicorn's 30 s timeout) | **0.6 s** |
| Demo-user seeding runs per start | ~163 (3,423 log lines + a recursion error) | 1 |
| Unauthenticated write endpoints | **22** | **0** |
| Anonymous access to staff data lists | 5 endpoints | 0 |
| Test suite | 71 tests, 55 s | **133 tests, ~7 s** |
| Server errors / leaked secrets / "undefined" text in the 3,822-request sweep | n/a | 0 / 0 / 0 |
| JS errors in 66-page browser crawl | 4 | 0 |

## A. Security (fix first)
| # | Severity | Problem | Fix |
|---|---|---|---|
| S1 | **Critical** | On every start `create_app()` created **21 demo accounts with the public password `Hotel@123` in whatever database it was connected to, including your real Firestore**: `admin@`, `superadmin@`, `test1@gmail.com`, etc. It also reset `role`/`is_active` of any existing user with those emails (re-enabling a disabled admin). | `app/demo_mode.py`: demo accounts exist only in the in-memory demo DB, never with Firebase. First admin for real deployments: `BOOTSTRAP_ADMIN_*` env vars. |
| S2 | **Critical** | If Firebase failed to initialise and `FLASK_ENV` was not `production` (default is development; the Procfile didn't set it) the app **silently ran on the demo DB with those accounts**. | Credentials configured but broken: app refuses to start. No credentials: demo DB only if demo mode is allowed. Procfile defaults to production. |
| S3 | **Critical** | **22 write routes needed no login**: change any dining order status, create/edit/delete housekeeping and laundry tasks, maintenance tickets, security incidents, concierge and service requests, facility bookings, doctor calls, reviews. Staff lists (tasks, tickets, incidents, concierge requests: guest names and rooms) were readable by anyone. | New `access(read, write)` decorator applied to each route with the right roles; fields whitelisted; `tools/audit_app.py --writes-only` and a test fail if any unauthenticated write returns. |
| S4 | **Critical** | **Payments:** any signed-in guest could mark their own bill paid without paying (`simulate-pay`); for an unknown transaction id it skipped the owner check and fell through to a hard-coded demo booking `bk_5521`. The "OTP" was printed on the page, in the page script and in server logs. Any user could open another guest's payment page (phone number shown) and regenerate their OTP. A plain `GET` created transaction records for any id. The UPI QR paid a hard-coded `hotel@icici`. | Outside demo mode: only staff confirm payments; unknown transactions are 404; owner-or-staff checks on every payment page and API; no OTP generated/shown/logged; payee from `UPI_PAYEE_VPA`. Demo mode behaves as before. |
| S5 | **Critical** | **Order prices came from the browser**: any dish for ₹1, negative quantity = negative total, non-numeric quantity = 500 error. | Prices and availability come from the server menu; quantity 1-25; unknown items rejected. |
| S6 | **High** | **Order status:** anyone could set any status (served, paid, cancelled). The delivery-OTP check accepted any non-empty code (it rejected only the literal string `wrong_otp`) plus hard-coded `1234` / `119284`. Sending "delivered" twice **billed the room twice**. Missing orders returned success. | Staff set statuses; a guest may only cancel their own order before cooking starts; real code comparison (constant time); manager override if no code was issued; room charge posted once; status validated. |
| S7 | **High** | **CSRF** was skipped for any logged-in session that had not yet been given a token, and entirely disabled in tests, so it was never tested. | Required for every logged-in state-changing request; constant-time compare; dedicated tests. |
| S8 | **High** | `firestore.rules`: any signed-in user could read all users and write rooms/menu; `/settings` (which can hold payment keys) was readable by **anyone**. | Deny-by-default; only rooms/menu/facilities are public read-only. The app uses the Admin SDK, which ignores rules. |
| S9 | **High** | Procfile started with 4 workers and no `FLASK_ENV`; with no `SECRET_KEY` each worker invented its own, so logins broke randomly between workers. | `SECRET_KEY` mandatory outside dev/test; Procfile defaults to production. |
| S10 | Medium | Login page embedded all demo emails and the password in its JavaScript even when the chips were hidden (caught by my own test while fixing S1). | Demo block only rendered in demo mode. |
| S11 | Medium | Stored raw request bodies (mass-assignment): concierge and service requests let users set owner/status/any field. Newsletter check allowed e-mail enumeration; export was open to spreadsheet-formula injection. | Whitelisted fields, server-set owner/status; newsletter check answers only for the signed-in user; CSV cells neutralised. |

## B. Functional bugs
| # | Problem | Fix |
|---|---|---|
| F1 | **Startup recursion**: seeding the demo DB called `get_db()`, which built another demo DB, ~160 levels deep, hashing 21 passwords at each (53 s boot). | DB published before seeding; thread-safe init. |
| F2 | **Records silently lost in the demo DB**: ids were `<ms>_<random 100-999>`; same-millisecond adds collided and overwrote each other (2 of 21 users vanished in a test run). | uuid ids; test adds 3,000 records and counts them. |
| F3 | `/staff/concierge` rendered the **housekeeping** task board: concierge requests could never be seen. | New concierge board (New / In progress / Closed, start/complete/cancel). Status values validated. |
| F4 | Kitchen screen showed **"undefinedx"** next to every item: seeded orders used `quantity`, the app uses `qty`. | Seeds fixed; kitchen and room-service screens accept either. |
| F5 | `startPolling is not a function` (script ran before `main.js`); polling every 3 s even in background tabs. | Fixed; polling slows in hidden tabs and on data-saver/2G. |
| F6 | **Newsletter was fake**: subscribe saved nothing; unsubscribe did nothing; admin page showed invented subscribers and "348 / 336 / 12"; export returned one fake row; check always said "subscribed". | Real storage, stats, list, export, unsubscribe. |
| F7 | Public reviews page showed **invented guest testimonials** when there were none. | Demo mode only. |
| F8 | Amounts like `₹25392.0`. | Indian grouping (`₹25,392`, `₹8,12,400`) via an `inr` filter on 25 templates. (My first version of this change broke `/manager/rates` for records with no price; the existing suite caught it; fixed and tested.) |
| F9 | "1 rooms". | Plural handled. |
| F10 | Guest support button emailed a **personal Gmail** address (and had no `mailto:`/`tel:`). | `SUPPORT_EMAIL` / `SUPPORT_PHONE`, defaults `support@nur-e-haya.com`. |
| F11 | Fake payment secrets (`sk_live_999`) in demo settings. | Removed. |

### Existing tests that encoded bugs (changed)
A guest moving their own order to "preparing"; a role called `cook` that exists nowhere in the app; success for a nonexistent order. They now use real roles and assert the new rules.

## C. Found but NOT fixed (needs your decision)
1. **No real payment gateway.** Outside demo mode staff must confirm payments by hand. For automatic confirmation integrate Razorpay/UPI with signed webhooks. There is also no SMS provider, so no real OTP.
2. **Delivery code for room-service orders** is never issued to the guest; outside demo mode a manager has to override. Needs a guest-visible code on the order-tracking page.
3. `POST /events/banquets` is a public enquiry form by design but has no rate limit or CAPTCHA (spam).
4. Role overlaps the audit still reports; probably intended, please confirm: accountant and manager can open `/admin/refunds`, front desk can open invoices, the chef can read `/api/admin/menu`.
5. Tours, transfers, local guide and doctor pages use **hard-coded placeholder catalogues**, not real data.
6. Live-update stream (`/api/sync/stream`) only maps channels for `user_role == 'guest'`; members/VIPs may receive no live updates (not verified).
7. About 3,500 `datetime.utcnow()` deprecation warnings in the test run.
8. Demo staff passwords (`Hotel@123`, 9 chars) break the app's own staff policy (10+). Fine for demo only.

## D. What I did not test
* **Real Firebase.** Everything ran on the in-memory demo database; the changed `get_db()` code path for real credentials is covered by tests with broken/missing credentials, not a live project.
* Full guest journeys clicked through in a browser (book, pay, check in, order, check out); I tested those flows through the APIs and the page crawl.
* Authorization on every `<id>` route: I probed 7 read and 10 write routes for cross-guest access (none found); that probe cannot prove the rest.
* Performance, load, and production hosting behaviour.
