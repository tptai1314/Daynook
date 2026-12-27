# Daynook — All-in-One Personal Productivity Web App / PWA

Daynook is a full-stack personal productivity Web Application / PWA built with a **Rust (Axum + SQLx + PostgreSQL)** backend and a **Next.js 15 (TypeScript strict)** frontend, designed around a cohesive notebook experience linking **Yearly Plans → Goals → Weekly Plans → Daily Tasks → Deep Focus (Pomodoro) → Productivity Analytics**.

## Architecture & Engineering Highlights

- **Strict 4-Layer Clean Architecture** across both backend and frontend:
  - `domain/` — Pure entities, value objects, validation rules, and domain errors (zero framework or database imports).
  - `service/` — Application use cases depending strictly on `domain` and repository/notifier port traits.
  - `repository/` — PostgreSQL adapters using 100% SQLx parameterized queries, plus optional SMTP/webhook adapters.
  - `presentation/` — HTTP handlers, DTOs, middleware, and React UI components.
- **Security-First Authentication**:
  - Argon2id salted password hashing.
  - Dual-token JWT session stored strictly in **`HttpOnly; SameSite=Lax`** cookies (`daynook_access` + rotating `daynook_refresh` with reuse detection and revocation).
  - CSRF guard (`X-Requested-With: Daynook`), strict `CORS_ORIGIN` allowlist, fail-fast environment validation with redacted `Debug` logging, and Row Level Security (RLS) defense-in-depth across all 23 PostgreSQL tables.
- **Contract-First OpenAPI 3.1**:
  - Single source of truth at `shared/contracts/openapi.yaml` generating TypeScript API types via `openapi-typescript`.
- **Dual-Aesthetic Design System**:
  - Instant (< 50ms) DOM-attribute switching between **Sketch / Bullet Journal** (`Playpen Sans`, dot-grid notebook paper, organic ink borders & hand-drawn SVG checkboxes) and **Basic Minimalist Flat** (`Be Vietnam Pro`, crisp flat surfaces & `Lucide Icons`), plus 10 color palettes and Light / Pure Dark (`#000000`) modes.
- **Isolated Unit Tests from Day 1**:
  - Backend: `cargo test` using in-memory fake repositories (no database required) and `clippy::unwrap_used = "deny"`.
  - Frontend: `vitest` + `@testing-library/react`.

## Tech Stack

| Layer | Technologies |
|---|---|
| **Frontend (`apps/web`)** | Next.js 15 (App Router), React 19, TypeScript (strict), Tailwind CSS v4, TanStack Query, Zod, `@dnd-kit`, Recharts, Dexie (IndexedDB), Vitest |
| **Backend (`services/api`)** | Rust (2021), Axum 0.8, Tokio, SQLx 0.8, Argon2id, `jsonwebtoken`, `axum-extra`, `lettre`, `rust_xlsxwriter`, `tracing` |
| **Database & Infra** | PostgreSQL 16/17 (local Docker Compose or managed cloud PostgreSQL such as Supabase), Mailpit (local SMTP dev inbox) |
| **API Contract** | OpenAPI 3.1 (`shared/contracts/openapi.yaml`) + `openapi-typescript` |

## Repository Structure

```text
.
├── apps/web/                    # Next.js 15 TypeScript PWA (Clean Architecture)
│   └── src/
│       ├── app/                 # App Router pages ((auth), (app))
│       ├── domain/              # Pure validation schemas & theme rules
│       ├── service/             # Auth & Theme providers / application hooks
│       ├── repository/          # Generated OpenAPI types & credentialed API client
│       ├── presentation/        # Dual-aesthetic CSS tokens & shared UI primitives
│       └── __tests__/           # Vitest unit tests
├── services/api/                # Rust Axum + SQLx Backend (Clean Architecture)
│   ├── migrations/              # SQLx migrations (23 tables, indexes, RLS lockdown)
│   ├── src/
│   │   ├── config.rs            # Fail-fast ENV loader with secret redaction
│   │   ├── domain/              # Pure Rust domain models, validators & errors
│   │   ├── service/             # Use cases & mockable repository/notifier traits
│   │   ├── repository/          # SQLx PostgreSQL & optional SMTP adapters
│   │   └── presentation/        # Axum router, handlers, DTOs, cookie & CSRF middleware
│   └── tests/unit/              # Isolated unit tests with fake repositories
├── shared/contracts/
│   └── openapi.yaml             # Canonical OpenAPI 3.1 REST specification
├── infra/docker/
│   └── docker-compose.yml       # Local PostgreSQL 16 + Mailpit stack
├── dev.ps1                      # One-command Windows dev launcher
└── .env.example                 # Complete environment variable template
```

## Quickstart

### 1. Configure Environment
```powershell
Copy-Item .env.example .env
```
Update `.env` with your PostgreSQL `DATABASE_URL` (local Docker PostgreSQL or cloud PostgreSQL session pooler with `?sslmode=require`) and strong random values for `JWT_SECRET` and `JWT_REFRESH_SECRET`.

### 2. Run Full Stack (Turborepo TUI with Auto-Reload)
```powershell
pnpm install
pnpm dev
```
This launches both `@daynook/api` (Rust Axum with auto-reload) and `@daynook/web` (Next.js 15 Turbopack) inside a single interactive terminal UI (`↑`/`↓` to switch tabs, `Ctrl+C` to stop both).

You can also use the Windows launcher script with Docker PostgreSQL + Mailpit:
```powershell
# Start Docker PostgreSQL + Mailpit and open BE/FE in separate Windows Terminal tabs
.\dev.ps1

# Or split panes side-by-side without Docker
.\dev.ps1 -SkipDocker -Split
```

## Testing & Quality Checks

```powershell
# Backend unit tests & strict lints
cd services/api
cargo test
cargo clippy --all-targets -- -D warnings

# Frontend typecheck, lint, unit tests & production build
cd apps/web
pnpm typecheck
pnpm lint
pnpm test
pnpm build
```

## Roadmap

- [x] Monorepo setup, Docker stack, OpenAPI 3.1 contract & 23-table PostgreSQL schema with RLS
- [x] Email/Password + `HttpOnly` JWT authentication with refresh rotation, CSRF guard & zero-setup workspace seeding
- [x] Dual-aesthetic theme system (`Vẽ tay` / `Basic`, 10 palettes, Light & Pure Dark)
- [x] **MOD-01**: Smart Daily Task Management (Today view, Up Next, 100 subtasks with 100% auto-complete/revert, 4 recurrence rules, group-scoped 6-dot DnD, 9s Undo toast, reminders, Daily Note & 100% fireworks)
- [ ] **MOD-02 & MOD-04**: Goals & Vision + Weekly/Yearly Planning with 2-way task synchronization
- [ ] **MOD-03**: Fair-Calculated Tick & Numeric Habit Tracker
- [ ] **MOD-05**: Background Pomodoro Deep Focus & 5-Stage Daily Forest
- [ ] **MOD-06**: Multi-Period Analytics, Field-Level Multi-Device Sync, Offline IndexedDB Buffer, Excel Export & Embedded Audio Player
