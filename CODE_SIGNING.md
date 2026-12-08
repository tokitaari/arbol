# Code signing policy

Windows releases of Arbol (`arbol.exe`, `arbol-gui.exe` and the
`…-setup.exe` installer) are signed.

Free code signing provided by [SignPath.io](https://about.signpath.io),
certificate by [SignPath Foundation](https://signpath.org).

## What gets signed

Only binaries built by this repository's
[Release workflow](.github/workflows/release.yml) on GitHub Actions, from the
source code in this repository, for a tagged version. Every signing request is
approved manually by an approver before it is signed.

## Team roles

| Role | Members |
| --- | --- |
| Committers and reviewers | [tokitaari](https://github.com/tokitaari) |
| Approvers | [tokitaari](https://github.com/tokitaari) |

Changes from anyone outside this team come in as pull requests and are
reviewed before they are merged. Members use multi-factor authentication for
GitHub and SignPath.

## Privacy policy

This program will not transfer any information to other networked systems
unless specifically requested by the user or the person installing or
operating it.

Arbol only reads file and folder names, sizes and the NTFS Master File Table
on your own computer to show disk usage. It has no telemetry, no update
check and no online features. **Help → Arbol on GitHub** opens the project
page in your browser only when you click it. Settings are stored locally.
