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

The fast NTFS scan needs administrator rights. The MSIX declares the
restricted capability `allowElevation` so **Restart as administrator** works
in the Store version. The Store reviews restricted capabilities strictly:
explain in the submission's *Submission options → Restricted capabilities*
why it's needed (reading the NTFS Master File Table read-only for a fast
disk usage scan, only after the user clicks Restart as administrator), and
consider asking `reportapp@microsoft.com` beforehand. If it's refused, set
the variable `STORE_ALLOW_ELEVATION` to `false`: the Store version then
always uses the normal (slower) folder scan.

### Store listing

- Privacy policy URL:
  `https://github.com/tokitaari/arbol/blob/main/CODE_SIGNING.md#privacy-policy`
- Store logo: `assets/arbol.png` (1024×1024). Screenshot: `docs/screenshot.png`.
- Tile images are in `packaging/msix/Assets/`.
