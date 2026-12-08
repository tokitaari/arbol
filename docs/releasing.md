# Releasing, signing and the Microsoft Store

Notes for maintainers.

## Cutting a release

1. Set the version in `Cargo.toml` (`[workspace.package] version`) and merge
   to `main`.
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

## Microsoft Store

Arbol is submitted as a Win32 app (EXE installer), so the Store installs the
signed `…-setup.exe` from the GitHub Release.

- Partner Center → Apps and games → New product → *EXE or MSI app*,
  reserve the name.
- Package URL: the versioned release asset, e.g.
  `https://github.com/tokitaari/arbol/releases/download/v0.1.0/arbol-v0.1.0-windows-x64-setup.exe`
- Architecture: x64. Installer parameters for silent install:
  `/VERYSILENT /SUPPRESSMSGBOXES /NORESTART`
- Privacy policy URL:
  `https://github.com/tokitaari/arbol/blob/main/CODE_SIGNING.md#privacy-policy`
- Store logo: `assets/arbol.png` (1024×1024). Screenshots: `docs/screenshot.png`.
- Each new version: update the package URL to the new release asset.
