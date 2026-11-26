# Sorabbyngo App Store

The native application discovery and management interface for Sorabbyngo OS.

Sorabbyngo App Store is designed around native RPM applications and repositories. It provides a graphical interface for discovering applications, viewing metadata, and managing installed software.

## Project status

The current implementation includes:
- Rust workspace with separate UI, core, catalog, and package crates.
- AppStream XML catalog parsing and validation.
- Application search and discovery.
- Application detail pages.
- Publisher metadata and package trust represented separately.
- A package backend abstraction.

The privileged RPM package backend and repository integration are not yet implemented.

## Architecture

| Crate | Responsibility |
|---|---|
| `store-core` | Shared application, package, publisher, and installation models |
| `store-catalog` | AppStream metadata parsing and validation |
| `store-package` | Native package backend abstraction |
| `store-ui` | GTK4 graphical application |

The App Store is a client of the Sorabbyngo OS application platform. Application launching and installed-app discovery should use the shared platform rather than duplicate those responsibilities.

## Technology

- Rust, edition 2024
- GTK4
- Serde
- AppStream-compatible XML metadata
- Native RPM package ecosystem

The project does not target Flatpak, Snap, or AppImage.

## Build requirements

Install the Rust toolchain and GTK4 development dependencies.

On Fedora:

```bash
sudo dnf install gtk4-devel
```

Format, test, and check the workspace:

```bash
cargo fmt --all -- --check
cargo test --workspace
cargo check --workspace
```

Run the application:

```bash
cargo run -p store-ui
```

## Application catalog

The UI reads its AppStream XML catalog from:

`/usr/share/sorabbyngo-app-store/catalog.xml`

For development, override the path:

```bash
SORABBYNGO_APPSTORE_CATALOG=/path/to/catalog.xml cargo run -p store-ui
```

The catalog parser validates application metadata and reports rejected components. The UI does not invent fallback application listings when the catalog cannot be loaded.

## Security direction

The intended package-management architecture enforces these boundaries:
- The GTK application is an unprivileged client.
- Privileged package operations are delegated to a separate system service.
- Authorization is handled through D-Bus and Polkit.
- RPM repository metadata and package signatures must be verified.
- Publisher identity verification is distinct from package-signature trust.
- Repository origin and package protection status remain explicit.

These are design requirements, not claims that the corresponding backend protections are already implemented.

## License

GPL-3.0-or-later.
