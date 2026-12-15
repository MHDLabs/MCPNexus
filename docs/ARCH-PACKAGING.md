# Arch Linux Packaging

## Package contents

The repository includes an initial PKGBUILD at `packaging/arch/PKGBUILD` and a user service unit at `packaging/systemd/mcpnexus.service`.

The package installs:

- `/usr/bin/mhd-mcp`
- `/usr/lib/systemd/user/mcpnexus.service`
- License and user documentation under `/usr/share/doc/mcpnexus`

## Build from a tagged source release

The PKGBUILD expects a matching Git tag named `v${pkgver}`. A release tag must not be created until the release workflow has built and tested that exact commit.

Build with a clean Arch build environment:

```sh
makepkg --cleanbuild --syncdeps --check
```

The package's `check()` function runs the workspace tests using the release profile. The GitHub Actions Arch job separately checks formatting, tests, Clippy and a release build.

## Run as a user service

After installing the package:

```sh
systemctl --user daemon-reload
systemctl --user enable --now mcpnexus.service
mhd-mcp status
mhd-mcp logs --follow
```

The service runs as the logged-in user. It does not require root and inherits that user's environment. Desktop integrations require a graphical user session and its relevant environment variables (including `SWAYSOCK` for Sway IPC).

To stop and disable it:

```sh
systemctl --user disable --now mcpnexus.service
```

Do not enable both the systemd user service and an independently started daemon at the same time.

## Release status

This is packaging infrastructure, not a declaration that the package is release-ready. The tag, clean Arch package build, target desktop integration, and end-to-end remote MCP workflow must all be verified before production use.
