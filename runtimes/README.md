# Runtimes

Owns concrete execution engines that run agents, inference workloads, background workers and compatibility environments.

## Scope
- Agent execution engines and sandbox adapters when they are reusable across OS services.
- Local inference backends, model loading, accelerator dispatch and inference lifecycle.
- Worker execution environments, resource isolation and runtime compatibility layers.
- Runtime packaging, lifecycle telemetry and resource accounting.

## Boundary
Core owns platform-neutral authorization, scheduling and lifecycle contracts. A runtime implements those contracts; it must not redefine policy or grant itself capabilities. Platform-specific mechanisms belong in `platforms/`. AgentOS orchestration and privileged service APIs belong in `services/`.

Add a runtime subdirectory only when a concrete implementation and its tests/build responsibility exist. Do not move abstract Core contracts here.
