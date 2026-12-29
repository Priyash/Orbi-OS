# Cross-Domain Tests

Owns integration and conformance tests whose behavior spans more than one domain.

## Scope
- Core–Fabric contract and distributed handoff tests.
- End-to-end agent delegation, approval, revocation and audit flows.
- Local/cloud inference routing and privacy regression suites.
- Cross-platform compatibility, resilience, performance and security tests.
- Hardware-in-the-loop suites and reproducible test fixtures.

## Boundary
Keep unit tests next to the implementation they test. Keep platform-specific regression suites with their platform until they become cross-platform. Tests must exercise public interfaces and explicit capability boundaries rather than reaching into private component state.

Organize suites by scenario or conformance profile, and document required hardware/services for non-host tests.
