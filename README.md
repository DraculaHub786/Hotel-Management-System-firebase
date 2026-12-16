# 🏨 Nur-e-Haya — Enterprise Luxury Hotel Management OS (Rust + React)

A high-performance, mobile-first Hotel Management SaaS platform built with a **Rust (`Axum`)** REST/SSE backend, a **Node.js / React (`TypeScript` + `Vite`)** Single-Page Application, dual **Firebase Firestore / In-Memory Demo** storage, and the warm **Quiet Luxury Design System** (Light, Dark, and Auto system themes).

---

## 📋 Table of Contents
1. [Key Highlights & Architecture](#-key-highlights--architecture)
2. [Smartphone-First Adaptive UI](#-smartphone-first-adaptive-ui)
3. [Visual Showcase Gallery](#-visual-showcase-gallery)
4. [Quick Start Guide (Local Development)](#-quick-start-guide-local-development)
5. [Environment Variables & Security Modes](#-environment-variables--security-modes)
6. [Predefined Demo Credentials & Accounts](#-predefined-demo-credentials--accounts)
7. [Staff Onboarding & Invitation Workflow](#-staff-onboarding--invitation-workflow)
8. [Role-Based Routes & Portal Map](#-role-based-routes--portal-map)
9. [Project Structure](#-project-structure)
10. [Running Automated Tests & CI](#-running-automated-tests--ci)
11. [Deployment](#-deployment)
12. [License](#-license)

---

## 🌟 Key Highlights & Architecture

- **Sub-Millisecond Rust (`Axum`) Backend**: Asynchronous HTTP + Server-Sent Events (`/api/sync/stream`) server with gzip compression, structured `{ "ok": true, "data": ... }` / `{ "ok": false, "errors": {}, "message": ... }` JSON envelopes, HMAC-SHA256 signed `HttpOnly` session cookies, constant-time `X-CSRF-Token` verification, bcrypt password hashing, and rate-limited login & OTP endpoints.
- **Reactive React (`Vite`) SPA**: Single-bundle client navigation (`~86 kB` gzipped JS) replacing legacy multi-page template reloads—preserving persistent folio cart state, instant live theme switching, real-time SSE updates, and role-aware portals.
- **Dual-Database Architecture (`MemoryDb` vs `FirestoreDb`)**:
  - **Demo Mode (`MemoryDb`)**: In-memory seeded catalog (**21 user accounts**, **34 rooms**, **151 menu items**, **26 dining tables**, **22 facilities**, demo bookings/orders/transactions/broadcasts).
  - **Production / Firebase Mode (`FirestoreDb`)**: Native Firestore v1 REST client with RS256 Service Account OAuth2 JWT token caching and a write-invalidating 60-second TTL collection cache. **Demo mode and demo accounts can never run alongside Firebase credentials.**
- **Automated Cross-Department Workflows**:
  - **Front Desk Check-Out → Housekeeping**: Checking out a room automatically sets room state to `cleaning`, dispatches a `turnover` housekeeping task, creates a role notification, and pushes a real-time SSE event.
  - **Housekeeping Fault → Maintenance → Room Unblock**: Reporting an issue blocks the room in `maintenance` and creates a ticket; resolving the ticket (requiring a resolution note) unblocks the room back to `available`.
  - **Dining POS → Kitchen KDS → Room Folio**: Server-side menu pricing (`MAX_ITEM_QTY = 25`, 5% VIP member discount, 5% GST, 2.5% service charge) transmits tickets live to KDS and posts `room_charge` folios on verified delivery.
- **Integrated 24/7 Digital Concierge**: Rule + regex + keyword NLP assistant loaded from `backend/data/chatbot_kb.json` (40 intents) with persistent conversation history and live concierge escalation.

---

## 📱 Smartphone-First Adaptive UI

Designed explicitly for seamless thumb-friendly use across foldables (`280px`), phones (`360px–430px`), landscape mobile, tablets (`769px–1024px`), and desktop (`>=1025px`):

- **Bottom Thumb Navigation (`<= 768px`)**: Fixed 5-slot thumb bar (`4` role-contextual primary portals + `Menu` drawer button) with `env(safe-area-inset-bottom)` padding.
- **Accessible Slide-Over Drawer**: Role-grouped navigation links, active user badge, staff shift clock-in toggle, Escape-key & backdrop dismiss.
- **Zero Horizontal Overflow**: Strict `overflow-x: clip` shell, responsive grids collapsing cleanly to 1 column under `360px`, and collapsible mobile search bar.
- **Mobile Stacked Cards (`ResponsiveDataView`)**: Wide desktop tables automatically switch to scannable action cards on smartphones.
- **Touch & Input Ergonomics**: `>= 44px` interactive hit targets, `16px` mobile inputs (preventing iOS Safari zoom), bottom-sheet modals, and floating chatbot controls anchored above the bottom bar.

---

## 📸 Visual Showcase Gallery

> Reference UI captures from `screenshots/` (Quiet Design System layout & role portals):

| Editorial Landing (`/`) | Guest Stay Hub (`/dashboard`) |
| :---: | :---: |
| ![Landing Page](screenshots/landing.png) | ![Guest Dashboard](screenshots/guest_dashboard.png) |

| Sign In Portal (`/login`) | Guest Registration (`/signup`) |
| :---: | :---: |
| ![Sign In Screen](screenshots/login.png) | ![Sign Up Screen](screenshots/signup.png) |

| Suites & Availability (`/rooms`) | Gourmet Dining Menu (`/menu`) |
| :---: | :---: |
| ![Rooms Catalog](screenshots/rooms_explore.png) | ![Dining Menu](screenshots/menu_dining.png) |

| Front Desk Command (`/staff/front-desk`) | Housekeeping Board (`/staff/housekeeping`) |
| :---: | :---: |
| ![Room Status Board](screenshots/frontdesk_board.png) | ![Housekeeping Board](screenshots/housekeeping_kanban.png) |

| Kitchen Display KDS (`/staff/kitchen`) | Maintenance Queue (`/staff/maintenance`) |
| :---: | :---: |
| ![Kitchen KDS](screenshots/kitchen_kds.png) | ![Maintenance Queue](screenshots/maintenance_queue.png) |

| Executive Admin (`/admin`) | Financial Analytics (`/admin/analytics`) |
| :---: | :---: |
| ![Admin Overview](screenshots/admin_overview.png) | ![Revenue Analytics](screenshots/admin_revenue.png) |

| Global Settings (`/super-admin/settings`) | Security Command (`/staff/security`) |
| :---: | :---: |
| ![Global Settings](screenshots/superadmin_settings.png) | ![Security Log](screenshots/security_incidents.png) |

---

## 🚀 Quick Start Guide (Local Development)

### 1. Prerequisites
- **Rust Toolchain**: `rustc` & `cargo` `1.89+`
- **Node.js & npm**: Node.js `v20+` (tested on `v22.17.1` / `npm 11.4.2`)
- *(Optional)* **Firebase Project** with Cloud Firestore enabled and a Service Account JSON key (not needed for Demo Mode)

### 2. Build the React Frontend
```bash
npm install --prefix frontend
npm run build --prefix frontend
```
This outputs the production SPA bundle into `frontend/dist/`, which the Rust backend automatically serves with SPA route fallback.

### 3. Start the Backend Server

#### Option A — One-Command Demo Mode (Zero Setup, In-Memory Seeded Data)
If `firebase-credentials.json` exists in your folder, the launcher automatically bypasses Firestore and activates Demo Mode on **`http://127.0.0.1:5000`**:

**Windows (PowerShell):**
```powershell
.\start-demo.ps1
```

Or manually:
```powershell
npm run build --prefix frontend
$env:FIREBASE_CREDENTIALS_PATH="__nonexistent__.json"
$env:DEMO_MODE="true"
cargo run --manifest-path backend/Cargo.toml
```

**macOS / Linux:**
```bash
FIREBASE_CREDENTIALS_PATH="__nonexistent__.json" DEMO_MODE=true cargo run --manifest-path backend/Cargo.toml
```

#### Option B — Real Firebase Firestore Mode
Place `firebase-credentials.json` in the repository root (or set `FIREBASE_CREDENTIALS_JSON` / `FIREBASE_CREDENTIALS_BASE64`) and ensure `DEMO_MODE=false`:
```bash
cargo run --manifest-path backend/Cargo.toml
```

Open **`http://127.0.0.1:5000`** in your browser.

*(Optional Frontend Hot-Reload Dev Mode: run `npm run dev --prefix frontend` on `http://localhost:5173`, which proxies `/api` and `/static` requests directly to Rust on port `5000`.)*

---

## ⚙️ Environment Variables & Security Modes

| Variable | Required | Default | Description |
| :--- | :--- | :--- | :--- |
| `HOST` | No | `0.0.0.0` | Server bind address |
| `PORT` | No | `5000` | Server listening port |
| `FLASK_ENV` / `APP_ENV` | No | `development` | `development`, `testing`, or `production` |
| `SECRET_KEY` | Yes in prod | Dev key in dev | Secret key for HMAC-SHA256 signed session cookies |
| `DEMO_MODE` | No | Auto in dev without creds | `true` / `false`; startup fails if `true` while Firebase creds exist |
| `ALLOW_DEMO_IN_PROD` | Only if demo in prod | `false` | Required alongside `DEMO_MODE=true` when env is `production` |
| `DEMO_PASSWORD` | No | `Hotel@123` | Shared password for seeded demo accounts (in-memory DB only) |
| `FIREBASE_CREDENTIALS_PATH` | Firebase mode | `firebase-credentials.json` | Path to Google Service Account key JSON |
| `FIREBASE_CREDENTIALS_JSON` | Alternative | — | Raw Service Account JSON string |
| `FIREBASE_CREDENTIALS_BASE64` | Alternative | — | Base64-encoded Service Account JSON |
| `BOOTSTRAP_ADMIN_EMAIL` | First real deploy | — | One-time initial `super_admin` creation in real Firestore |
| `BOOTSTRAP_ADMIN_PASSWORD` | First real deploy | — | Must be `10+` chars with `>=1` digit and `>=1` symbol |
| `UPI_PAYEE_VPA` | Real payments | `hotel@icici` (demo only) | Required outside Demo Mode (`503` if unset) |
| `GOOGLE_CLIENT_ID` | Optional | — | OAuth Client ID for Google ID token verification |
| `ALLOWED_ORIGINS` | Prod CORS | Localhost + Render URL | Comma-separated allowed CORS origins in production |

---

## 🔐 Predefined Demo Credentials & Accounts

When running in **Demo Mode** (`DEMO_MODE=true`), **21 accounts** are automatically seeded in memory (use the **Guest Sign In** tab for guests/members and the **Staff Portal** tab for staff/management, or click a quick-fill chip on `/login`):

> 🔑 **Default Password (Demo Mode Only)**: `Hotel@123`

| Role / Department | Email | Role Redirect Portal | Scope |
| :--- | :--- | :--- | :--- |
| **Super Admin** | `superadmin@nur-e-haya.com` | `/admin` | Global settings, audit logs, admin management, impersonation |
| **System Admin** | `admin@nur-e-haya.com` | `/admin` | Executive dashboard, analytics, staff roster, CRM, refunds |
| **Admin Tester** | `test1@gmail.com` | `/admin` | Alternate administrator test account |
| **General Manager** | `manager@nur-e-haya.com` | `/manager` | Occupancy KPIs, 7-day calendar, broadcasts, reports, shifts |
| **Front Desk** | `frontdesk@nur-e-haya.com` | `/staff/front-desk` | Arrivals/departures queue, walk-ins, room board, night audit |
| **Housekeeping** | `cleaning@nur-e-haya.com` | `/staff/housekeeping` | Turnover tasks, mark clean, report maintenance faults |
| **Head Chef** | `chef@nur-e-haya.com` | `/staff/kitchen` | Kitchen Display System (KDS) & dish prep lifecycle |
| **Kitchen Staff** | `kitchen@nur-e-haya.com` | `/staff/kitchen` | Kitchen prep queue & inventory stock |
| **Captain Waiter** | `waiter@nur-e-haya.com` | `/dining/tables` | Table floorplan seating, busing, turnover alerts |
| **Room Service** | `roomservice@nur-e-haya.com` | `/staff/room-service` | Room service order delivery queue |
| **Dining Cashier** | `cashier@nur-e-haya.com` | `/dining/tables` | Dining billing, POS & UPI settlement |
| **Laundry** | `laundry@nur-e-haya.com` | `/staff/laundry` | Guest laundry & linen batch tracking |
| **Maintenance** | `maintenance@nur-e-haya.com` | `/staff/maintenance` | Engineering tickets & automatic room unblocking |
| **Security** | `security@nur-e-haya.com` | `/staff/security` | Security incident command & logs |
| **Valet** | `valet@nur-e-haya.com` | `/staff/security` | Valet & gate security operations |
| **Concierge** | `concierge@nur-e-haya.com` | `/staff/concierge` | Guest requests, transfers, chat escalations |
| **Bellhop** | `bellhop@nur-e-haya.com` | `/staff/concierge` | Bell desk & luggage requests |
| **Senior Accountant** | `accountant@nur-e-haya.com` | `/accounts/ledger` | Financial ledger, settlements & taxes |
| **Spa Specialist** | `spa@nur-e-haya.com` | `/wellness/spa` | Wellness & spa bookings |
| **VIP Club Member** | `member@nur-e-haya.com` | `/dashboard` | Automatic 5% member privilege + loyalty points |
| **Guest Traveler** | `user@nur-e-haya.com` | `/dashboard` | Bookings, dining orders, concierge, UPI QR checkout |

---

## 👥 Staff Onboarding & Invitation Workflow

Staff roles cannot self-register via `/signup`. Onboarding uses signed, expiring invite tokens:
1. An `admin` (or `super_admin` when inviting another `admin`/`super_admin`) generates an invitation at `/admin/staff/invite` (`POST /api/admin/staff/invite`).
2. The staff member opens `/invite/<token>` directly **or** navigates to `/signup` → **Staff Invite** tab to redeem the token.
3. Setting a compliant staff password (**minimum 10 characters, at least 1 digit, and 1 special symbol**) activates the staff account and creates an authenticated session immediately.

> 🎟️ **Pre-Seeded Demo Invite (Demo Mode)**: `inv_demo_hsk_123` (`housekeeping` / `dept_hsk`) is pre-seeded in memory—click **Use Demo Invite** on `/signup` or visit `/invite/inv_demo_hsk_123`.

---

## 🛡️ Role-Based Routes & Portal Map

| Portal / Screen | Route | Access | Backend APIs |
| :--- | :--- | :--- | :--- |
| **Landing & Catalog** | `/`, `/rooms`, `/rooms/:id`, `/menu`, `/menu/{foods,drinks,snacks}`, `/facilities`, `/events/banquets`, `/reviews` | Public | `GET /api/rooms`, `/api/rooms/available`, `/api/menu`, `/api/facilities`, `/api/crm/reviews` |
| **Auth & Recovery** | `/login`, `/signup`, `/forgot-password`, `/invite/:token` | Public | `POST /api/auth/login`, `/api/auth/google`, `/api/auth/register`, `/api/auth/forgot-password`, `/api/invite/:token/accept` |
| **Guest Hub & Checkout** | `/dashboard`, `/cart`, `/checkout`, `/pay/:txnId/otp`, `/pay/:txnId`, `/confirmation/:id`, `/my-bookings`, `/dining/order/:orderRef` | Signed-in | `POST /api/cart/checkout`, `/api/auth/verify-otp`, `/api/payment/create-qr`, `/api/transactions/:id/simulate-pay` |
| **Concierge & Loyalty** | `/concierge/request`, `/services/request`, `/crm/loyalty`, `/account`, `/notifications` | Signed-in | `GET/POST /api/concierge/requests`, `/api/service-requests`, `/api/crm/loyalty*`, `/api/user/profile` |
| **Front Desk** | `/staff/front-desk`, `/frontdesk/walkin`, `/frontdesk/night-audit`, `/frontdesk/guests` | Front Desk, Manager, Admin | `/api/front-desk/queue`, `/checkin`, `/checkout`, `/mark-clean`, `/walkin`, `/night-audit` |
| **Kitchen & Dining POS** | `/staff/kitchen`, `/staff/kitchen/menu`, `/dining/tables`, `/staff/room-service`, `/dining/inventory` | Kitchen, Chef, Waiter, Admin | `/api/kitchen/orders`, `/api/orders`, `/api/orders/:id/status`, `/api/dining/tables*`, `/api/dining/inventory` |
| **Housekeeping & Laundry** | `/staff/housekeeping`, `/housekeeping/lost-found`, `/housekeeping/linen`, `/staff/laundry` | Housekeeping, Laundry, Admin | `/api/housekeeping/tasks*`, `/report-issue`, `/lost-found`, `/linen`, `/api/laundry/tasks*` |
| **Maintenance & Security** | `/staff/maintenance`, `/maintenance/preventive`, `/maintenance/assets`, `/staff/security`, `/staff/security/flags`, `/security/visitors`, `/security/parking`, `/security/emergency` | Maintenance, Security, Admin | `/api/maintenance/*`, `/api/security/*` |
| **Concierge & Events** | `/staff/concierge`, `/concierge/transfers`, `/events/calendar`, `/events/enquiries` | Concierge, Events, Front Desk, Admin | `/api/concierge/*`, `/api/events/*` |
| **Accounts & Manager** | `/accounts/ledger`, `/accounts/invoices/:id`, `/accounts/qr-verify`, `/accounts/settlement`, `/accounts/taxes`, `/manager`, `/manager/calendar`, `/manager/announcements`, `/manager/reports`, `/manager/shifts` | Manager, Accountant, Admin | `/api/manager/*`, `/api/announcements/*`, `/api/accounts/*` |
| **Admin & Super Admin** | `/admin`, `/admin/analytics`, `/admin/staff`, `/admin/staff/invite`, `/admin/rooms`, `/admin/menu`, `/admin/facilities`, `/admin/bookings`, `/admin/refunds`, `/admin/newsletter`, `/super-admin/audit-log`, `/super-admin/settings`, `/super-admin/admins`, `/super-admin/impersonate` | Admin, Super Admin | `/api/admin/*`, `/api/super-admin/*` |

---

## 📁 Project Structure

```text
.
├── backend/
│   ├── Cargo.toml                  # Rust dependencies (Axum, Tokio, Reqwest, Bcrypt, QRCode)
│   ├── data/                       # Exported catalog & KB JSON datasets
│   │   ├── chatbot_kb.json
│   │   ├── facilities.json
│   │   ├── menu_items.json
│   │   ├── rooms.json
│   │   └── tables.json
│   ├── src/
│   │   ├── main.rs                 # Binary server entrypoint
│   │   ├── lib.rs                  # Library root for integration tests
│   │   ├── config.rs               # Environment & Demo Mode guardrails
│   │   ├── error.rs                # Uniform JSON API error/success envelopes
│   │   ├── state.rs                # AppState (DB, SyncHub, Catalog, RateLimiter)
│   │   ├── auth/mod.rs             # Session cookies, CSRF, bcrypt, RBAC, rate limits
│   │   ├── db/                     # DbBackend trait, MemoryDb, FirestoreDb, Seeder
│   │   ├── services/               # Server pricing, QR generator, Chatbot engine
│   │   ├── sync/mod.rs             # Broadcast SSE SyncHub
│   │   └── routes/                 # Domain Axum routers + SPA dist fallback
│   └── tests/
│       └── api_integration.rs      # End-to-end Rust HTTP integration tests
├── frontend/
│   ├── package.json                # React 18, TypeScript, Vite, Vitest, Lucide icons
│   ├── vite.config.ts              # Vite dev proxy (/api, /static) & Vitest setup
│   ├── index.html                  # Root HTML shell with early theme script
│   └── src/
│       ├── main.tsx & App.tsx      # Router & providers
│       ├── styles/quiet.css        # Quiet Light/Dark tokens + mobile-first responsive CSS
│       ├── context/                # AuthContext, CartContext, ThemeContext, ToastContext
│       ├── hooks/useSync.ts        # Live EventSource sync hook
│       ├── lib/                    # API client, INR formatter, role navigation map
│       ├── components/             # AppShell, ChatbotWidget, Modal, ResponsiveDataView
│       └── pages/                  # Landing, Auth, Catalog, Guest, Payment, Staff & Admin portals
├── static/images/                  # Room & trust badge media assets served at /static/images
├── screenshots/                    # Documentation screen gallery
├── docs/                           # Security & audit notes
├── firestore.rules                 # Cloud Firestore security rules
├── .github/workflows/ci.yml        # GitHub Actions (Rust Cargo test + React Vitest & build)
├── Procfile & render.yaml          # Deployment manifests
└── README.md
```

---

## 🧪 Running Automated Tests & CI

### Rust Backend Integration Tests
Tests `MemoryDb` seeding, CSRF middleware, RBAC + audit log denial, server-side tamper-proof checkout pricing, checkout → housekeeping → maintenance unblock automation, payment hardening outside demo mode, and chatbot responses:
```bash
cargo test --manifest-path backend/Cargo.toml
cargo test --manifest-path backend/Cargo.toml
```

### React Frontend Unit & Build Verification
Tests INR Indian digit grouping, role navigation configuration, bottom thumb navigation, accessible mobile drawer, and TypeScript production bundling:
```bash
npm test --prefix frontend
npm run build --prefix frontend
.\start-demo.ps1 (run in the project directory for demo run)
```

Continuous Integration runs both suites automatically via [`.github/workflows/ci.yml`](.github/workflows/ci.yml).

---

## ☁️ Deployment

`render.yaml` and `Procfile` are configured for Rust + React multi-stage builds:
1. Build command:
   ```bash
   npm ci --prefix frontend && npm run build --prefix frontend && cargo build --release --manifest-path backend/Cargo.toml
   ```
2. Start command: `./backend/target/release/nur-e-haya-server`
3. Set `FLASK_ENV=production`, `DEMO_MODE=false`, `SECRET_KEY`, `FIREBASE_CREDENTIALS_BASE64`, and `UPI_PAYEE_VPA` in your hosting environment.

---

## 📄 License
This project is open-source under the [MIT License](LICENSE).

## Demo 
[Click Here](https://hotel-management-system-lp6b.onrender.com)
