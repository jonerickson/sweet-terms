# Sweet Terms

**A living-city lease tycoon game.** Everyone shares one small, glowing city called Crumbtown, where a hundred thousand citizens commute, shop and carry their purchases home. Sign a lease, open a shop, and try to become somebody's regular. Getting rich comes from the paper: the rent you negotiated and the renewal option you remembered to exercise.

The city is simulated in Rust ten times a second and drawn in the browser with WebGPU. Takings come from simulated citizens who actually walk through your door.

> [!NOTE]
> Sweet Terms is in active development. The core loop is playable; the balance is a first pass, and some of what the design documents describe is not built yet.

## The game

1. **Find a parcel.** Crumbtown has a downtown, terraces, suburbs, shopping centres, a working waterfront, a stadium and a fairground. Location is a real choice: foot traffic is simulated, not assigned.
2. **Negotiate.** You get up to three offers on six terms: length, base rent, escalation, free rent, build-out allowance and a renewal option. Each landlord bargains differently.
3. **Open a shop.** Choose a bakery, lunch counter, boutique, night spot or corner grocer, then set its prices and hours.
4. **Mind the books.** Rent goes out and takings come in once a real day. A lease year is a real week, so critical dates come round quickly.
5. **Climb the ladder.** Players are ranked by Dough plus the deposits they hold. Go under and the bank gives you a second batch.

Sealed bids, subleases, Slack reminders and live events are designed but not built. See [what is playable now](docs/design/game-design.md#what-is-playable-now).

## How it works

```mermaid
flowchart LR
    sim["sim:run<br/>owns the city, 10 ticks/s"]
    redis[("Redis")]
    web["Web process<br/>HTTP and WebSocket"]
    db[("PostgreSQL")]
    browser["Browser<br/>React and WebGPU"]
    jobs["Scheduler<br/>rent and takings"]

    sim -- "tick frames, keyframes" --> redis --> web
    web -- "binary WebSocket" --> browser
    browser -- "Inertia requests" --> web
    web <--> db
    sim <-- "shops, visits, footfall" --> db
    jobs <--> db
```

- **One authoritative simulation.** `crates/city-sim` is pure Rust with no framework, async runtime or I/O. Movement uses integer arithmetic only, so it is deterministic.
- **Departures, not positions.** The server sends only who set off, and where to. The browser's GPU steps every citizen with the same arithmetic. In a recorded replay, it matched the server exactly for all 100,000 citizens after 3,000 ticks.
- **Money lives in PostgreSQL.** Every movement of Dough is a ledger entry posted under a lock on the player.

Measured on an Apple M4 Pro, single-threaded, with early placeholder citizen behaviour:

| Citizens | Tick p50 | Tick p99 | Speed against real time |
|---:|---:|---:|---:|
| 100,000 | 0.24 ms | 0.28 ms | 417× |
| 1,000,000 | 2.69 ms | 3.06 ms | 38× |
| 5,000,000 | 35.7 ms | 41.9 ms | 3× |

The [server design](docs/design/server.md) has the method and later results.

**Built with** [Laravel for Rust](https://laravel.com/rust/docs), Inertia, React, TypeScript, Tailwind CSS, [vgpu](https://www.npmjs.com/package/vgpu) and hand-written WGSL.

## Getting started

You will need:

- Rust 1.99 or newer
- Node.js 22.18+, 24.11+ or 26+
- PostgreSQL and Redis, both running
- A browser with WebGPU

```sh
git clone https://github.com/jonerickson/sweet-terms.git
cd sweet-terms

npm install
cp .env.example .env
createdb -h 127.0.0.1 -U postgres laravel   # or point DATABASE_URL at your own

cargo run -- key:generate
cargo run -- migrate
cargo run -- parcels:survey                 # records everything that can be leased

npm run dev
```

Open <http://localhost:8000> and choose **Sign in as the developer**, which is offered when `APP_ENV=local` and needs no credentials.

`npm run dev` starts the server, queue, simulation and Vite. Rent and takings are settled by the scheduler, which runs separately:

```sh
cargo run -- schedule:work
```

For a smoother city, `npm run dev:fast` runs the simulation with optimisations on.

### Configuration

These are the settings particular to the game. The rest of `.env.example` is standard framework configuration.

| Variable | Purpose | Default |
|---|---|---|
| `DATABASE_URL` | PostgreSQL connection | `postgres://postgres@127.0.0.1/laravel` |
| `REDIS_URL` | Carries the live city from the simulation to the web process | `redis://127.0.0.1:6379` |
| `GOOGLE_CLIENT_ID`, `GOOGLE_CLIENT_SECRET` | Google sign-in | none |
| `GOOGLE_WORKSPACE_DOMAIN` | The Workspace whose members may play; Google sign-in is closed until it is set | none |
| `SIM_TIMEZONE` | The city's clock, as an IANA name such as `America/Chicago` | `UTC` |
| `SIM_AGENTS` | Number of citizens | `100000` |
| `SIM_SEED` | Seed the city is generated from; survey the parcels again after changing it | `1` |

For Google sign-in, register `http://localhost:8000/auth/google/callback` as a redirect URI.

## Looking around

| On `/city` | What it does |
|---|---|
| Drag, scroll | Move around and zoom |
| <kbd>R</kbd> | Engine room: tick time, processor and memory |
| <kbd>`</kbd> | Debug overlay (add `?timers` for GPU pass times) |
| `?day=0.75` | Hold the light at one moment: 0.25 is sunrise, 0.5 noon, 0.75 sunset |
| `?quality=low` | Fix the quality tier |
| `?look=930,-990,300,10` | Open on a place: x, z, distance and, optionally, tilt |
| `?santa` | Send the sleigh out in any month |

## Development

| Task | Command |
|---|---|
| Rust tests | `cargo test --workspace` |
| Rust lint and format | `cargo clippy --workspace --all-targets -- -D warnings` and `cargo fmt --all` |
| Frontend tests | `npm test` |
| Frontend types and lint | `npm run types:check` and `npm run check` |
| Production assets | `npm run build` |
| Benchmark the simulation | `cargo run --release -- sim:bench --agents 1000000` |
| Export the city and a replay | `cargo run -- sim:export` |

A few things to know:

- **Only one simulation can run at a time.** A second waits for the first, then exits.
- **The city is saved** to `storage/app/private/world/snapshot.bin` and resumes from there. Delete the file to start afresh.
- **After changing the city or skyline generators,** run `parcels:survey` and `sim:export` again.
- **After changing how citizens move,** in either `crates/city-sim/src/world.rs` or `resources/js/shaders/agents/tick.wgsl`, export the city and open `/spikes/replay` to check that the two still agree.

### Project layout

```
crates/city-sim/       The simulation, city generator and wire protocol
src/actions/           What players do: leasing, shops, daily books
src/console/           sim:run, sim:bench, sim:export, parcels:survey
src/http/              Request handlers and middleware
src/realtime/          Relays the live city from Redis to sockets
resources/js/engine/   The WebGPU city
resources/js/net/      Browser side of the wire protocol
resources/js/pages/    Inertia pages, drawn as panels over the city
resources/js/shaders/  WGSL
tests/                 Feature tests
```

### Further reading

- [Game design](docs/design/game-design.md): rules, economy and what is playable
- [Server design](docs/design/server.md): simulation, netcode and persistence
- [Client design](docs/design/client.md): rendering, art direction and the app shell
- [AGENTS.md](AGENTS.md): conventions, and which files must change together

## License

See [LICENSE.md](LICENSE.md).
