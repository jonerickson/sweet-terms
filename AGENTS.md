# Laravel for Rust Application

This is a full-stack Laravel for Rust application with an Inertia + React + TypeScript + Tailwind frontend.

It is the home of **Sweet Terms**, a living-city lease tycoon game. Read `docs/design/` (game design, server, client) before making architectural changes; those documents record the decisions and the spike results behind them.

## Project Layout

- `src/app.rs` — Application configuration (`Application::configure()`), migrations, auth, routing, and middleware.
- `src/routes/` — Route definitions (`web.rs`, `api.rs`, `channels.rs`).
- `src/http/handlers/` — Request handlers organized by resource.
- `src/http/middleware/` — Application middleware (including `HandleInertiaRequests`).
- `src/models/` — Database models and factories.
- `src/config/` — Application configuration structs.
- `src/console/` — Console commands (`sim.rs`: the live city; `sim_bench.rs`: `sim:bench` and `sim:export`).
- `src/events/` & `src/listeners/` — Application events and listeners.
- `database/migrations/` — SQL migrations.
- `resources/js/pages/` — Inertia React page components.
- `tests/` — Feature and direct component tests (`#[laravel::test]`).
- `crates/city-sim/` — The authoritative city simulation (the skyline generator is `src/skyline/`: zoning in `mod.rs`, then `geometry`, `blocks`, `parks`, `attractions`), the street network (local streets, collectors, arterials and a highway) with its river and stadium, the zoned skyline and its leasable parcels, world snapshots, and the binary wire protocol. Pure Rust: no framework, async runtime, or I/O dependencies.
- `docs/design/` — Game, server, and client design documents.
- `resources/js/net/` — Browser decoders for the wire protocol and exported world files; they share golden bytes with the Rust tests.
- `src/realtime/` — The web process's side of the live city: the tick-frame relay from Redis to sockets and the static city tables.
- `src/actions/` — What players do, as plain functions (`mod.rs`: `Refusal`, why something was not done; `leasing.rs`: offers, signing, renewal, rent; `shops.rs`: opening, closing and takings; `books.rs`: the daily close and bankruptcy; `notes.rs`: the inbox; `figures.rs`: hourly counts, a tenant's books and what a prospect may learn of a parcel, which never includes a forecast). `src/support/negotiation.rs` holds lease terms and how each landlord bargains; `resources/js/support/terms.ts` repeats its rent sums and the rules quoted in copy (`ROUNDS`, `MAX_YEARS`, `LEASE_CAP`, `DEPOSIT_DAYS`, `SECOND_BATCH`, `STOCK_PERCENT`) for the browser, and `resources/js/support/landlords.ts` describes each landlord's temper in words, so change them together. Every movement of Dough goes through `LedgerEntry::post` on a player row held by `User::locked`. Shared test fixtures (`terms`, `tenant`) live in `src/testing.rs`.
- `resources/js/layouts/CityLayout.tsx` — The persistent layout that owns the city canvas, set as the default layout in `resources/js/app.tsx`; every game page renders as a `components/Panel.tsx` over it. The running city is held in `resources/js/engine/stage.ts`, which components read through its selector hooks (`useCity`, `useFailure`, `useCityStat`) so that only what changed re-renders. Brand colours and shadows are `@theme` tokens in `resources/css/app.css` (`text-ink`, `bg-paper`, `shadow-panel`); prop types shared by pages are in `resources/js/types.ts`. `pins` is shared with every page by `HandleInertiaRequests` as a once-prop the browser keeps for a minute; a handler that changes who holds or trades from a parcel flashes `city::PINS_STALE` on its redirect.
- `resources/js/engine/` — Rendering engine modules shared across pages.
- `resources/js/shaders/` — WGSL shared by the engine. `agents/tick.wgsl` must stay bit-identical to `advance` in `crates/city-sim/src/world.rs`; re-run `/spikes/replay` after changing either. `city/atmosphere.wgsl` and `engine/atmosphere.ts` are one model of the sky for the GPU and the CPU; change them together. Trade colours are named in `resources/js/support/trades.ts` and in `trade_colour` in `city/scene.wgsl`, and the 0.98 a tick that `agents/settle.wgsl` keeps of a shop's warmth is repeated in `CUSTOMERS_A_MINUTE` in `engine/citizens.ts`; change each pair together. The carnival pier's place and reach (`PIER_DOWNSTREAM_M`, `PIER_REACH` in the skyline) are repeated in `engine/fleet.ts`, which steers boats past it, and `OPENING` in `engine/liveCity.ts` is the view of that waterfront the city opens on. Shaders share definitions through the WGSL loader's `import`/`export` (`quad.wgsl`, `city/scene.wgsl`, `city/box.wgsl`); constants that TypeScript and WGSL must both hold (box kinds and prop palette in `engine/boxes.ts`, road and lane widths, `KERB_M`, `ERRANDS`) carry a comment at each site naming the other.
- `resources/js/spikes/` — Throwaway-quality measurement spikes (served under `/spikes/*`); results are recorded in `docs/design/`.

## Commands

- Run tests: `cargo test --workspace` (filter by name, e.g. `cargo test posts`; one crate with `cargo test -p city-sim`)
- Run app commands: `laravel <command>` (e.g. `laravel route:list`, `laravel list`, `laravel migrate`), or `cargo run -- <command>` if the `laravel` CLI is not installed
- Benchmark the simulation: `cargo run --release -- sim:bench --agents 1000000` (always `--release`; debug numbers are meaningless)
- Lint Rust: `cargo clippy --workspace --all-targets -- -D warnings`
- Format Rust: `cargo fmt --all`
- Export the city and a replay for the browser spikes: `cargo run -- sim:export` (writes `public/world/`, which is not committed)
- `sim:run` saves the city to `storage/app/private/world/snapshot.bin` and resumes from it; delete that file to start a fresh city
- Run the live city: `npm run dev` starts the server, queue, simulation (`sim:run`) and Vite together; `/city` needs Redis and a running `sim:run` (only one may run at a time; a second waits, then exits). On `/city`, backtick opens the debug overlay, `?day=0.7` and `?quality=low` fix the light (which otherwise follows the viewer's own clock) and the quality tier, `?look=930,-990,300,10` opens on one place (x, z and distance in metres from the middle of the city, and optionally the tilt in degrees above the horizon), and `?timers` adds per-pass GPU times to the overlay
- On any city page, R shows what the simulation says of itself (tick time, processor, memory; `/api/world/metrics`, written by `sim:run` once a second). `npm run dev` runs a debug simulation, whose times mean little: `npm run dev:fast` is the same with the simulation optimised, for showing it off
- Record everything in the city that can be leased in the database: `cargo run -- parcels:survey` (after `migrate`; safe to repeat, and needed again after any change to the city or skyline generators, as is `sim:export`)
- Sign in: Google only, for the Workspace named by `GOOGLE_WORKSPACE_DOMAIN` (with `GOOGLE_CLIENT_ID` and `GOOGLE_CLIENT_SECRET`). With `APP_ENV=local` the sign-in page also offers "Sign in as the developer", which needs no credentials
- After adding a migration, run `laravel migrate` before the simulation restarts: `sim:run` stops if a table it writes to is missing, and `npm run dev` only restarts it on the next source change
- Rent and takings are settled by the scheduler (`laravel schedule:work`); every city page needs `parcels:survey` to have run. Shops only get customers while `sim:run` is running
- Measure how many customers shops draw: `cargo run --release -- sim:bench --agents 100000 --ticks 864000 --shops` (a whole day, about five minutes; shorter runs sample each hour briefly and read low; add `--live` to trade from the shops in the database and report each player's own; re-tune `DOUGH_PER_THOUSAND_CUSTOMERS` in `src/actions/shops.rs` after changing shop choice)
- The city keeps real time in `SIM_TIMEZONE` (an IANA name; UTC if unset). On `/city`, `?santa` sends the sleigh out in any month
- Run frontend tests: `npm test`
- Typecheck frontend: `npm run types:check`
- Lint/format frontend: `npm run check` / `npm run check:fix`
- Build frontend assets: `npm run build` (or `npm run build:ssr` for SSR)

## Conventions

- The framework is pinned to an exact version in `Cargo.toml`. The game's real-time socket uses Axum's WebSocket extractor directly because the framework has no WebSocket route; keep such framework-adjacent code confined to the socket handler and, later, `src/realtime/`.
- Check the installed framework docs first. Never guess Laravel for Rust APIs from Laravel PHP or other Rust frameworks—use the `writing-laravel-rust-apps` skill to locate and read the exact Markdown docs for the installed `laravel-rust` version.
- Check sibling files before adding new code and match the application's existing patterns. Be disciplined about creating new folders—organize cleanly by domain, keep a model's factory and policy in the same file as the model, and group small sets of events or listeners together rather than splitting every type into its own file.
- Keep handlers lean and resource-oriented, using standard CRUD actions (`index`, `show`, `create`, `store`, `edit`, `update`, `destroy`). When an operation doesn't fit those verbs, create a focused sub-resource handler module rather than adding custom verb functions to an existing resource.
- Write expressive, direct, idiomatic Rust. Favor clear domain names, short cohesive functions, and shallow structure over layers of indirection (no speculative repositories or abstract wrappers). Use comments sparingly—only for a non-obvious *why*, never to narrate what the code does.
- Keep tests straightforward and focused on app behavior. Write HTTP feature tests (`app.get`, `app.post`, etc.) with subsystem fakes (`queue::fake`, `mail::fake`, etc.), and test jobs, listeners, and scheduled logic directly in their own test files. Verify changes with real tests rather than throwaway scripts, and do not test framework behavior itself.

## Skills

Load the relevant skill under `.agents/skills/` when working on these areas:

- `writing-laravel-rust-apps` — Locating version-matched framework docs, application structure, resource handlers, action functions, and Rust style.
- `database-and-models` — Models, typed queries, relationships, forward-only migrations, schema builder, and factories.
- `validation-and-input` — Typed request bodies (`Valid<T>`), query structs (`Query<T>`), authorization hooks, and custom rules.
- `auth-and-authorization` — Session/request authentication, auth pages, `#[policy]` structs, and permission checks.
- `queues-and-workflows` — Queued jobs, durable workflows, events, listeners, and scheduled tasks.
- `testing-laravel-rust-apps` — Writing feature tests, database/factory/seeder setup, faking subsystems, and testing jobs and scheduled code directly.
- `inertia-frontend` — Building Inertia v3 + React + TypeScript pages, forms, shared props, and Vite Plus assets.
