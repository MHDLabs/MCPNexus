# Contributing to MCPNexus

Thanks for helping improve MCPNexus. The project is implementing its approved MVP for Arch Linux, SwayFX, Wayland and Firefox. The repository contains Rust, TypeScript, JavaScript and packaging code. Source implementation, automated verification and real target-session verification are tracked separately.

## Before proposing a change

1. Read the project overview, architecture and implementation roadmap.
2. Review architecture decisions and the implementation plan.
3. Check the feature catalogue and security notes for known limitations.
4. Keep changes focused. Explain any scope or architectural change and update the relevant decision record.

## Product boundaries

- MCPNexus is a local computer-control runtime, not an AI model or autonomous agent.
- AI reasoning happens in a cloud provider or MCP client.
- Tool execution happens on the user's own computer through the shared Rust Core.
- The initial target is Arch Linux with SwayFX on Wayland and Firefox.
- The cloud relay is provisioned in the user's own Cloudflare account.
- The daemon, CLI, MCP dispatcher and Tauri dashboard use one shared Core and Tool Registry.
- Headless operation must remain independent of Tauri, WebKit and a graphical session.
- Do not describe a source-only capability as target-platform verified.

## Documentation standards

- All repository documentation and UI copy are English-only.
- Maintain one canonical README.md; do not add translated README variants.
- Keep the roadmap and feature catalogue aligned with the actual source and CI state.
- Record platform limitations and unverified assumptions explicitly.
- Prefer concrete acceptance criteria over vague claims such as “fully supported”.
- Keep examples consistent with the implemented CLI and configuration.
- The project is licensed under MIT. Preserve the existing license and notices.

## Runtime and dependencies

- Use Node.js 24.x for all Node-based tooling. The repository pins this in .nvmrc and .node-version; the Cloudflare package enforces the same major version.
- Install Cloudflare dependencies from cloudflare/ with npm ci.
- Keep the Rust workspace locked. Update Cargo.lock intentionally when dependencies change.
- Avoid adding runtime dependencies without a clear requirement and documented trade-off.

## Implementation standards

- Keep the Core independent from Tauri and the webview.
- Keep provider-specific behavior out of the MCP and tool layers.
- Keep desktop, Firefox and system integrations behind clear engine boundaries.
- Keep schemas and capability state in the shared Tool Registry.
- Validate capabilities at runtime where compositor, browser and accessibility support may vary.
- Add tests at the boundaries between IPC, the relay, MCP, the registry and local engines.
- Bound inputs, outputs, concurrency and long-running operations.
- Do not silently relax the restricted-by-default remote mutation policy.
- Treat terminal, filesystem, browser and accessibility access as local-user capabilities, not as sandboxed execution.

## Validation

GitHub Actions is the canonical validation environment for this repository. The workflow checks:

- Rust formatting, workspace tests and Clippy.
- Cloudflare Worker type checking and tests under Node.js 24.
- Dashboard and Firefox JavaScript syntax.
- Arch Linux workspace tests, Clippy, release builds and makepkg.

State exactly which checks passed. Do not claim real SwayFX, WebKitGTK, tray-host, Firefox-profile or deployed Cloudflare interoperability verification unless those tests were actually performed on the target environment.

## Pull requests and changes

A good change explains the problem, intended result, affected components and documentation, tests performed, and any remaining limitations. Include screenshots for meaningful dashboard visual changes when available. Avoid unrelated formatting or generated-file churn.

For the maintainer's automated development workflow, changes are committed directly to main; create or delete branches only when explicitly requested.

## Security and privacy

Never commit secrets, access tokens, private keys or real user data. Keep Cloudflare client and daemon credentials separate. Do not expose production credentials in examples, screenshots, logs or test fixtures. Report security issues privately rather than publishing an exploit or sensitive data.
