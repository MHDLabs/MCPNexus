# Arch Linux Packaging

## Package contents

The repository includes an initial PKGBUILD at `packaging/arch/PKGBUILD` and a user service unit at `packaging/systemd/mcpnexus.service`.

The package installs:

- `/usr/bin/mhd-mcp`
- `/usr/bin/mcpnexus-dashboard`
- `/usr/share/applications/mcpnexus.desktop` and the hicolor application icon
- `/usr/lib/systemd/user/mcpnexus.service`
- Firefox Native Messaging manifest under `/usr/lib/mozilla/native-messaging-hosts/`
- Firefox extension source under `/usr/share/mcpnexus/firefox-extension/`
- License and user documentation under `/usr/share/doc/mcpnexus`

## Build from a tagged source release

The PKGBUILD expects a matching Git tag named `v${pkgver}`. A release tag must not be created until the release workflow has built and tested that exact commit.

Build with a clean Arch build environment:

```sh
makepkg --cleanbuild --syncdeps --check
```

The package's `check()` function runs the locked workspace test suite. The `build()` function compiles the workspace release binaries. The GitHub Actions Arch job checks formatting, full-workspace tests, Clippy, both release binaries and a real `makepkg` run using the exact workflow commit as its source. It uploads the package, binaries, PKGBUILD and SHA256 checksums as a workflow artifact only after all steps pass.

## Run as a user service

After installing the package:

```sh
systemctl --user daemon-reload
systemctl --user enable --now mcpnexus.service
mhd-mcp status
mhd-mcp logs --follow
```

The service runs as the logged-in user. It does not require root and inherits that user's environment. Desktop integrations require a graphical user session and its relevant environment variables (including `SWAYSOCK` for Sway IPC). The Tauri dashboard requires WebKitGTK/GTK and the system tray host. Firefox tools require Firefox, the installed Native Messaging manifest and the extension loaded into the user's profile. AT-SPI tools require an active accessibility bus, normally provided by `at-spi2-core`, and applications that expose the relevant interfaces.

To stop and disable it:

```sh
systemctl --user disable --now mcpnexus.service
```

Do not enable both the systemd user service and an independently started daemon at the same time.

## Release status

This is packaging infrastructure, not a declaration that the package is release-ready. The tag, clean Arch package build, target desktop integration, and end-to-end remote MCP workflow must all be verified before production use.
