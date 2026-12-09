# chargesim — OCPP 1.6J Charger Simulator

**English** | [繁體中文](README.zh-TW.md)

A charge point simulator written in Rust. It acts as the communication layer of EV charger firmware: it spawns many virtual charge points, simulates vehicles plugging in, authorization, charging and unplugging, and talks to a Central System (CSMS) over OCPP 1.6J (JSON over WebSocket).

```text
chargesim (one process = multiple sites) ──OCPP 1.6J / WebSocket──▶ CSMS
```

> **Status: early development.** Chargers can connect, register, send heartbeats and report connector status, and can be controlled from a web console. Charging sessions are not implemented yet. See [Roadmap](#roadmap).

## Goals

- Manage multiple logical sites in one process, with up to 50 independent charge points across the service; site grouping does not allocate or limit power.
- Three start modes: AutoCharge (`VID:` + vehicle MAC), RFID, and App (`RemoteStartTransaction`).
- Persist meter readings and open transactions so restarts continue counting instead of resetting.
- Signed meter values for Eichrecht (OCMF, ECDSA secp256r1).
- Control the simulation from a web console, a terminal UI (Ratatui) and a local REST API.
- Deterministic runs: a fixed seed reproduces the same IDs and behavior.

## What works today

| Component | Status |
| --- | --- |
| OCPP-J framing: CALL / CALLRESULT / CALLERROR parse and serialize | Implemented, tested |
| Message models: BootNotification, Heartbeat, StatusNotification, Authorize | Implemented, tested |
| `ws://` connection, registration, heartbeat, status, reconnect | Implemented, tested |
| TOML config with mixed AC/DC chargers, `run` command | Implemented, tested |
| REST API and web console: add/remove chargers, plug, fault, disconnect, OCPP log | Implemented |
| Site CRUD, scoped charger creation, batch Runtime/network operations, stopped-device edits | Implemented, tested |
| `wss://`, Basic Auth | Not yet |
| Authorization, transactions, MeterValues, remote commands | Not yet |
| Terminal UI | Not yet |

The full list of the 28 OCPP 1.6 actions and their status is in [docs/features/README.md](docs/features/README.md).

## Getting started

Requirements: Rust stable (edition 2024).

```bash
git clone https://github.com/Hiroshiyz/chargesim.git
cd chargesim
cargo run --example fake_csms                          # terminal 1: local fake CSMS
cargo run -- run --config simulator.example.toml         # terminal 2: simulator
```

Open <http://127.0.0.1:8090> for the web console. The multi-site example is `simulator.example.toml`; legacy `station.example.toml` remains supported. To use your own CSMS, copy the config and change `csms_url`. Press Ctrl+C to stop.

Stopping a Runtime retains device settings; starting it creates a new Session and sends BootNotification. Dynamic changes are in memory only and are not written back to TOML. Site power remains unavailable until actual metering is implemented.

To get a specific release (no release has been published yet; `v0.1.0` is planned for M1):

```bash
git clone --branch v0.1.0 https://github.com/Hiroshiyz/chargesim.git
```

## Roadmap

| Milestone | Scope | Done when |
| --- | --- | --- |
| M1 | Single charger online: Boot → Heartbeat → StatusNotification | An existing CSMS sees the charger online |
| M2 | Full charging session on one charger | Transaction energy is correct |
| M3 | TOML config, multiple chargers, token pool, three start modes | 10–50 chargers run at once without interfering |
| M3.5 | Eichrecht signed meter values | The CSMS can verify signatures |
| M4 | CLI, Ratatui TUI, control API, remote commands | Operable from TUI and API |

## Documentation

Most project documents are written in Traditional Chinese.

| Document | Contents |
| --- | --- |
| [PRD](docs/PRD.md) | Product requirements and open questions |
| [Architecture](docs/ARCHITECTURE.md) | Layers, tasks, channels, clock, persistence |
| [OCPP rules](docs/OCPP_RULES.md) | Shared OCPP 1.6J protocol rules |
| [Coding standards](docs/CODING_STANDARDS.md) | Rust coding rules |
| [Testing](docs/TESTING.md) | Unit, protocol, integration and concurrency tests |
| [ADRs](docs/adr/README.md) | Architecture decision records |
| [Feature specs](docs/features/README.md) | Per-action specs and acceptance cases |

## Contributing

Read [CONTRIBUTING.md](CONTRIBUTING.md) before opening a pull request. In short: branch from `main`, use Conventional Commits, and make sure `cargo fmt`, `cargo clippy -- -D warnings` and `cargo test` pass. `main` is protected; only the maintainer merges.

## References

- [Open Charge Alliance — OCPP downloads](https://openchargealliance.org/download-ocpp/)
