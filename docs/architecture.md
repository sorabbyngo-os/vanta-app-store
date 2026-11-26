# Architecture
## Design principles
Sorabbyngo App Store is the application-management client for
Sorabbyngo OS. It provides application discovery and user interaction.
Privileged system changes belong to a separate package-management service.

The application ecosystem belongs to Sorabbyngo OS. The App Store must
remain independent of any particular desktop environment.

The distribution strategy targets native RPM packages and RPM-MD
repositories. Flatpak, Snap, and AppImage are out of scope.
## Workspace components
store-core
Defines shared domain models:
- Application and application identity
- Categories and package references
- Publisher identity and verification state
- Screenshot metadata
- Installation states
- Package origin and package trust
- Installed application records
This crate must remain independent of GTK and package-manager
implementations.
store-catalog
Parses AppStream-compatible XML into the shared application model.

Responsibilities include:
- Recognizing supported application component types
- Extracting names, summaries, descriptions, publishers, categories,
  icons, screenshots, licenses, and project URLs
- Mapping application components to native RPM package names
- Validating metadata and reporting rejected components
- Handling localization and malformed XML safely
Catalog metadata is untrusted input. Parsing must not execute content
or interpret metadata as application code.
store-package
Defines the interface between the App Store and a native package backend.

It currently provides:
- Package operation types
- Transaction states and records
- Package manager error types
- The PackageBackend trait
It does not yet implement repository access, dependency resolution,
RPM transactions, or privileged operations.
store-ui
Provides the GTK4 user interface.

Current functionality:
- Catalog loading
- Application listing and live search
- Application detail navigation
- Display of catalog-provided metadata
The UI must not directly execute privileged RPM commands.
## Planned package-management architecture
The intended flow is:
GTK4 App Store
      |
      v
Application and package services
      |
      v
Package backend interface
      |
      v
Unprivileged D-Bus client
      |
      v
Privileged package service
      |
      v
Native RPM and repository infrastructure


The privileged service will be responsible for authorization,
repository configuration, metadata refresh, dependency resolution,
signature verification, transaction execution, and transaction
reporting.

Polkit will govern authorization for privileged actions.
## Trust model
Publisher identity and package artifact trust are independent.

Publisher verification answers whether Sorabbyngo has verified the
identity of the publisher.

Package trust answers whether the package artifact and its signing key
satisfy the configured package-signature policy.

A verified publisher does not automatically make every package trusted.
Likewise, a package signed by a trusted repository key does not
independently establish the publisher's identity.

Package origin must also remain distinct, including official,
community, third-party, and local package sources.
## Repository direction
The intended software distribution model uses native RPM packages and
RPM-MD repositories.

The future repository implementation must account for:
- Repository metadata integrity
- Metadata signature verification
- RPM package signature verification
- Explicit repository trust configuration
- Official, community, and third-party repository separation
- Safe metadata refresh and transaction error handling
AppStream metadata provides application-discovery information. It does
not replace RPM package metadata or package-signature checks.
## Security boundaries
The GTK process remains unprivileged. Package operations will be
requested through a narrowly scoped system service over D-Bus.

The service must independently validate every request. It must not
trust package IDs, repository selections, or other parameters merely
because they originated from the App Store UI.

Authorization, transaction validation, repository policy, signature
verification, and error reporting belong at the privileged boundary.
## Development boundaries
Keep domain logic and catalog parsing independent of GTK.

Keep privileged operations outside the UI process.

Do not represent planned functionality as implemented functionality.
Until a real backend is integrated, package operations must remain
unavailable rather than being simulated as successful.
