# Security, demo mode and deployment

## Demo logins (kept on purpose, now safe)
The quick-login chips on the sign-in page show the different account types. They are a **demo-mode feature**:

| | Demo mode ON | Demo mode OFF |
|---|---|---|
| Database | in-memory, per process, resets on restart | Firebase Firestore |
| Demo accounts (21) | seeded, password `Hotel@123` (or `DEMO_PASSWORD`) | **do not exist** |
| Login page | quick-login chips + "Demo mode" banner | plain sign-in form, no demo credentials anywhere in the page |
| Sample data (menu, rooms, reviews, orders) | yes | no invented data |

Demo mode is decided in one place, `app/demo_mode.py`:
* **ON** when `DEMO_MODE=true`, or when `DEMO_MODE` is unset, `FLASK_ENV` is development/testing and **no Firebase credentials** are configured (so `python app.py` on a laptop and CI keep working).
* **Never together with Firebase:** demo mode + Firebase credentials = the app refuses to start.
* **Production** needs `ALLOW_DEMO_IN_PROD=true` as well (a public showcase with no real data and no Firebase).
* If Firebase credentials are configured but broken the app **fails to start**. It no longer silently switches to the demo database.

### Environment variables
| Variable | Purpose |
|---|---|
| `FLASK_ENV` | `production` on real deployments (the Procfile now defaults to it) |
| `SECRET_KEY` | **required** outside development/testing |
| `FIREBASE_CREDENTIALS_BASE64` / `_JSON` / `_PATH` | real database |
| `DEMO_MODE`, `ALLOW_DEMO_IN_PROD`, `DEMO_PASSWORD` | demo mode (see above) |
| `BOOTSTRAP_ADMIN_EMAIL`, `BOOTSTRAP_ADMIN_PASSWORD` | create the first super admin on a real deployment: set both once (password 10+ chars, a digit, a symbol), deploy, sign in, **remove both** |
| `UPI_PAYEE_VPA` | your UPI id for the payment QR (required outside demo mode) |
| `SUPPORT_EMAIL`, `SUPPORT_PHONE` | contact details shown on the guest dashboard |

## First deployment checklist (Render / Heroku)
1. Set `FLASK_ENV=production`, `SECRET_KEY`, `FIREBASE_CREDENTIALS_BASE64`, `UPI_PAYEE_VPA`.
2. Set `BOOTSTRAP_ADMIN_EMAIL/PASSWORD`, deploy, sign in, then delete those two variables.
3. Deploy `firestore.rules` (they now deny all client access; the server uses the Admin SDK).
4. Open `/login`: there must be **no** demo chips and no banner.
5. **If an earlier version ran against your real Firebase project:** it created accounts such as `admin@nur-e-haya.com`, `superadmin@nur-e-haya.com`, `test1@gmail.com` with the public password `Hotel@123`. Delete them (or change their passwords) in the `users` collection **now**, then rotate the session secret.

## Payments (read before going live)
There is no payment-gateway integration in this repository. Outside demo mode:
* guests cannot mark their own bill paid; **staff confirm** receipt (cash / UPI seen on the bank app);
* no OTP is generated, shown or logged (there is no SMS provider);
* the QR uses `UPI_PAYEE_VPA`, and only the transaction owner or staff can open a payment page.
For automatic confirmation you need a real provider webhook (Razorpay/UPI collect) that verifies a signature.

## Tools
* `python tools/audit_app.py` : requests every route as anonymous and as each role; reports server errors, leaked secrets, bad text, permission holes. `--writes-only` tests unauthenticated writes.
* `pytest` : 133 tests (`test_demo_mode_security.py`, `test_audit_fixes.py` are the audit regression tests).
