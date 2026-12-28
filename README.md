# Orbi OS

An intelligent computing environment built around voice and visual interaction, accountable agents, adaptive local/cloud inference, and explicit privacy controls.

## Engineering status

Current baseline: v1.8 / milestone 3.3 in active development.

Security-sensitive components remain experimental until Rust CI, platform integration, and hardware-backed trust services are validated.

## Architecture

- Rust-first trusted core
- Narrow C/C++ platform and inference adapters
- Capability-scoped agent execution
- Local-first inference with explicit cloud consent
- Durable task lifecycle and revocation
- Linux sandbox reference implementation and seL4 structural preflight

## Validation

See `docs/VALIDATION_REPORT_3.3.md` for the current validation boundary. Do not treat the prototype sandbox or keystore interfaces as production security certification.
