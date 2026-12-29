# Orbi AgentOS host reference runtime

This is an executable reference for the AgentOS control flow, not a privileged
production daemon. Its planner is an injected interface: a local inference
adapter may propose a plan, but model output is untrusted and must pass the
same deterministic validation. The production adapter must call the existing
`orbi-inference-router`; it must honor `LOCAL_ONLY`, and cloud inference must
require a current Trust Authority consent contract. No network/cloud fallback
is implemented by this host reference.

## Execution contract

1. The planner receives only an explicit, bounded context capsule.
2. It proposes a versioned JSON plan with one root and bounded delegated agent
   identities. Each child lists its own capabilities; no inheritance occurs.
3. The runtime rejects duplicate/unknown identities, invalid ancestry, excess
   fan-out, oversized plans/arguments, unsupported operations, cycles, and
   capabilities that do not cover the exact tool/operation/resource tuple.
4. Tools come from a static `ToolRegistry`. The planner cannot supply a shell
   command, Python module, URL fetcher or executable implementation.
5. The live `Authority` is checked before claim and again at dispatch. The
   production implementation must return a short-lived authenticated
   authorization lease over Trust Authority IPC and support revocation.
6. `ToolExecutor` is a boundary, not an inline function. Production must route
   through `orbi-supervisor` and `orbi-execution`, use a signed execution
   profile, and launch a separate cgroup/seccomp/bubblewrap worker. The test
   executor is deliberately in-process and is not a security boundary.
7. High-impact operations require a receipt bound to the exact canonical
   operation digest, owner, Space, plan, node and expiry. The receipt is
   reverified immediately before dispatch.
8. State transitions are transactional in SQLite WAL. In-flight work becomes
   quarantined after restart; non-idempotent uncertain results are never
   automatically replayed. Events are hash chained and verifiable.
9. Optional `ArtifactSink` writes results to the Space Store as immutable
   content-addressed artifacts. The journal retains only result digests and
   artifact references, not raw tool results.
10. One-shot and recurring triggers are durable. A recurring trigger creates
    a fresh plan instance, rather than resetting completed node state.

## Local validation

```sh
PYTHONPATH=platform/agent-runtime python3 -m unittest discover \
  -s platform/agent-runtime -p 'test_*.py' -v
```

The SQLite database in this host adapter is not encrypted. Production must put
it inside the protected Trust Authority storage boundary with platform-backed
key management, strict file ownership, backup/retention policy and IPC access.
The event hash chain detects modification but is not a signature and does not
prevent an attacker with database write access from rewriting the whole chain.

## Integration still required

- Implement the production planner adapter against the local-first inference
  router and signed cloud-consent contracts.
- Implement authenticated Rust/Python IPC and map Trust Authority denials,
  approval receipts, capability leases and revocation epochs.
- Implement the `ToolExecutor` over the native supervisor and signed execution
  profiles; enforce hard wall-clock/CPU/memory/output quotas and cancellation.
- Implement the `ArtifactSink` against `orbi-space-store` and protected blob
  storage, including data-class and retention enforcement.
- Connect durable triggers to `orbi-scheduler` and platform event subscriptions.
- Add Android Binder service and target-specific voice/audio/notification
  adapters. The current UI remains a prototype.
- Run Rust CI, target Linux cgroup/bubblewrap tests, device integration,
  penetration tests and formal threat-model review.
