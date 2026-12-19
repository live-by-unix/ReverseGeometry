# Installation

## Windows

Download the NSIS installer (`ReverseGeometry_*-setup.exe`) or the portable
`.exe` from the latest GitHub Release. The installer does not require admin
rights (per-user install).

## macOS

Open the `.dmg`, drag ReverseGeometry to Applications. On first launch you may
need to right-click → Open if Gatekeeper warns (the app is unsigned).

## Linux

- **AppImage**: `chmod +x ReverseGeometry_*.AppImage && ./ReverseGeometry_*.AppImage`
- **deb**: `sudo apt install ./reversegeometry_*_amd64.deb`
- **rpm**: `sudo dnf install ./reversegeometry-*.x86_64.rpm`

Flatpak Steam installations are detected automatically; saves under the
Flatpak prefix are supported.

## Requirements

- Steam installed with Geometry Dash (App ID 322170) owned and installed.
- On Linux, Geometry Dash normally runs through Proton; saves live inside the
  Steam `compatdata` prefix and are detected automatically.
