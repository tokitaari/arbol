# Releasing, signing and the Microsoft Store

Notes for maintainers.

## Cutting a release

1. Move the `[Unreleased]` entries in `CHANGELOG.md` to a new
   `## [X.Y.Z] - YYYY-MM-DD` section (and update the links at the bottom),
   set the version in `Cargo.toml` (`[workspace.package] version`), and merge
   to `main`. The GitHub Release text is taken from that changelog section.
2. `git tag vX.Y.Z && git push origin vX.Y.Z`
3. The *Release* workflow builds Linux, macOS and Windows, builds the Windows
   installer (`arbol-vX.Y.Z-windows-x64-setup.exe`, Inno Setup), signs the
   Windows files if SignPath is set up, and publishes a GitHub Release.

## SignPath (Windows code signing)

Signing is skipped until the repository variable `SIGNPATH_ORGANIZATION_ID`
exists. To turn it on after SignPath Foundation accepts the project:

1. In SignPath: add the predefined *GitHub.com* trusted build system and link
   it to the project. Create two artifact configurations (below) and a
   signing policy (for example `release-signing`) that requires manual
   approval.
2. In GitHub → Settings → Secrets and variables → Actions:
   - secret `SIGNPATH_API_TOKEN`: API token of a SignPath user with
     submitter rights,
   - variables `SIGNPATH_ORGANIZATION_ID`, `SIGNPATH_PROJECT_SLUG`
     (e.g. `arbol`) and `SIGNPATH_POLICY_SLUG` (e.g. `release-signing`).
3. Tag a release. Each signing request waits for approval in SignPath.

Artifact configuration `binaries` (the two programs, uploaded as one zip):

```xml
<artifact-configuration xmlns="http://signpath.io/artifact-configuration/v1">
  <zip-file>
    <pe-file path="arbol-gui.exe" product-name="Arbol" product-version="${version}">
      <authenticode-sign />
    </pe-file>
    <pe-file path="arbol.exe" product-name="Arbol" product-version="${version}">
      <authenticode-sign />
    </pe-file>
  </zip-file>
</artifact-configuration>
```

Artifact configuration `installer`:

```xml
<artifact-configuration xmlns="http://signpath.io/artifact-configuration/v1">
  <zip-file>
    <pe-file path="arbol-v*-windows-x64-setup.exe" product-name="Arbol">
      <authenticode-sign />
    </pe-file>
  </zip-file>
</artifact-configuration>
```

(Check the exact syntax against the SignPath docs when creating them.)

## Microsoft Store (MSIX)

The Store gets an MSIX package. Microsoft signs it, installs and updates it
for users and removes it cleanly. The GitHub Release keeps the
SignPath-signed `.exe` files and installer.

1. Partner Center → Apps and games → New product → *MSIX or PWA app*,
   reserve the name.
2. Product identity page: copy *Package/Identity/Name*,
   *Package/Identity/Publisher* and *Package/Properties/PublisherDisplayName*
   into GitHub variables `STORE_IDENTITY_NAME`, `STORE_PUBLISHER` and
   `STORE_PUBLISHER_DISPLAY_NAME`.
3. Tag a release. The workflow run then has a `store-msix` artifact
   (`arbol-vX.Y.Z-windows-x64.msix`); upload it in the Partner Center
   submission under *Packages*.

### Admin rights (`allowElevation`)

The fast NTFS scan needs administrator rights. Microsoft's certification
team says the restricted capability `allowElevation` is "in most cases" not
approved for Store apps and is not pre-approved, so the Store version is
built without it unless the repository variable `STORE_ALLOW_ELEVATION` is
`true`. The Store version then always uses the normal folder scan and hides
**Restart as administrator** (it finds no `allowElevation` in the
`AppxManifest.xml` next to its executable). The fast scan stays available in
the zip and the installer from GitHub Releases.

To try `allowElevation` anyway, set `STORE_ALLOW_ELEVATION` to `true` and
give a detailed justification under *Submission options → Restricted
capabilities*: why the app needs it and which alternatives were considered,
the least-privilege limits (read-only volume access after an explicit
user click), safeguards against misuse, and an assurance that it is used
only for that purpose. A support contact is required under *Properties →
Support info*.

### Store listing

- Privacy policy URL:
  `https://github.com/tokitaari/arbol/blob/main/CODE_SIGNING.md#privacy-policy`
- Store logo: `assets/arbol.png` (1024×1024). Screenshot: `docs/screenshot.png`.
- Tile images are in `packaging/msix/Assets/`.
