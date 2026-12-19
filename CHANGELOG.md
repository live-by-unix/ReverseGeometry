# Changelog

All notable changes to ReverseGeometry are documented here.
Format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [1.0.0] - Unreleased

### Added
- Initial release: Steam detection and GD launch, Geode mod index browsing
  and management, save backup/restore (.rgbackup), achievements view,
  Boomlings account sync, Proton management on Linux, appearance and
  settings pages.

## [1.0.1] - 2026-12-19

### Fixed
- Linux game launch now goes through the detected Steam installation
  (`steam.sh`/`steam`/Flatpak) instead of relying on `xdg-open` URI-handler
  registration, which silently did nothing on systems without a handler.
