# FAQ

**Does RG replace Steam or launch GD directly?**
No. It launches through `steam://rungameid/322170` so Steam handles auth,
licensing, Proton, and updates.

**Will RG unlock achievements or modify saves?**
No. Achievements shown are GD's own reported progress from your local save;
RG never writes to `reportedAchievements` or Steam achievement data.

**Where are my passwords stored?**
Only in the OS credential store (keyring). The SQLite DB stores account
metadata, not secrets. See PRIVACY.md.

**Steam Cloud vs RG backups vs Boomlings?**
Three separate mechanisms: Steam Cloud syncs via Steam; RG backups are local
archives you control; Boomlings syncs to your GD account. They don't know
about each other.

**GD version shows "unknown"?**
Launch the game once with Geode installed so a loader log is written, then
rescan. Without Geode, RG falls back to the Steam buildid.

**Can I use RG without Geode?**
Yes — backup, achievements (limited), Proton, and settings work; the mod
browser requires Geode installed for installs to take effect.

**Does RG update itself?**
Settings can check GitHub Releases for a newer version and show release
notes, but in-app download/install is not implemented — install updates
manually from the release page. Checksums are published for every artifact.
