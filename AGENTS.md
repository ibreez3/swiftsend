# AGENTS.md

This file provides guidance for AI agents working on the SwiftSend codebase.

## Project Overview

SwiftSend is a LAN QUIC P2P file transfer tool with relay fallback. It consists of a shared Rust core library, a Rust server (Directory + Relay), and native UI clients (macOS SwiftUI, Windows WinUI 3).

## Build Commands

```bash
cargo build                  # debug build
cargo build --release        # release build
cargo test                   # run all tests
cargo test -p swiftsend-core # test only core crate
cargo clippy                 # lint
```

## Project Structure

- `crates/proto/` — Shared protobuf definitions (`signaling.proto`, `transfer.proto`)
- `crates/core/` — Rust core library (compiled as cdylib for FFI + rlib for server)
  - `src/identity/` — Ed25519 keypair, MAC device binding, key storage
  - `src/transport/` — QUIC transport (quinn), P2P connection, relay client
  - `src/protocol/` — File transfer protocol (chunking, checksum, resume, zip packing)
  - `src/signaling/` — gRPC client for Directory service
  - `src/ffi.rs` — C FFI interface for UI layers
- `crates/server/` — Server binary (Directory gRPC service + Relay QUIC proxy)
- `clients/macos/` — SwiftUI application
- `clients/windows/` — WinUI 3 + C# application

## Key Design Decisions

- **Identity**: userId = SHA-256(publicKey || MAC_address), self-registration, no SSO/AD/LDAP
- **Transport**: quinn (Rust QUIC), rustls for TLS (no OpenSSL dependency)
- **P2P first**: Bidirectional parallel connection attempts, auto-fallback to Relay on timeout
- **Relay**: Stateless byte-pipe forwarding, no file content parsing
- **Protocol**: Unified transfer protocol over QUIC streams (Control stream + Data streams)

## Conventions

- Language: Rust 2021 edition, minimum stable Rust 1.75+
- Error handling: `thiserror` for library errors, `anyhow` for application code
- Logging: `tracing` crate with structured spans
- Serialization: protobuf (prost) for protocol, serde_json for FFI boundary
- No emojis in code or comments

## Running Tests

```bash
cargo test --workspace
cargo test -p swiftsend-core -- --nocapture  # with stdout output
```

## Current Status

See [PLAN.md](PLAN.md) for phased execution plan and progress.
