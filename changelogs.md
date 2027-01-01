## Experimental DX12 sprite backport

- Vendor the published bevy_sprite_render 0.20.1 crate and apply the exact sprite shader fix from Bevy PR #26657 through Cargo's local patch mechanism.
- Keep other locked dependency versions intact. Build/test the experimental branch in CI and label its portable artifact dx12-backport, with upstream licenses and acceptance instructions included.
- Allow visual/gameplay acceptance on the patched build once verified on the reference Intel HD 620; R-8 remains open pending that check.

## Account linking recovery

- Refresh the account profile after cancelling a link whose response may have been lost, including cancellation retries and late cancellation commands.
- Preserve the offline state when profile refresh fails after pairing errors; keep provider actions disabled and expose the connection retry until the profile can be checked again.
- Add worker-loop regression tests with mocked HTTP/browser access for lost responses, consumed requests, cancellation retries and late cancellation. Keep the original session during linking.

## Account dialog and Worker capacity hardening

- Added a top-right Google/Discord account dialog with profile IDs, linked providers and authenticated linking.
- Cancel pairing on the server, retain failed cancellations for retry, preserve sessions during linking and handle throttling/backoff.
- Added private backend CI, bounded request bodies, native Cloudflare rate limit configuration, scheduled bounded cleanup and one-query profiles.
- Added regression coverage for modal input, linking, cancellation, traffic admission and cleanup.

0.1.0
- Kept server files local via /server/* in .gitignore and removed backend tests from public CI; Rust checks and portable builds remain in CI.
- Added Worker support for Discord OAuth and authenticated Google/Discord account linking, with a migration that preserves existing Google accounts and sessions.
- Added linked providers to /me, pending-request cancellation, provider-specific configuration, and CI coverage for linking, conflicts, expiry and migration.
- Documented Discord app setup and backend deployment. The client still exposes Google only; the agreed top-right account button and Google/Discord dialog are next.
- Added looping in-game music with pause/resume and refreshed score/best cards, pause controls and tray key hints.
- Added optional Google sign-in through Cloudflare Workers/D1 and Windows Credential Manager; local scores/settings remain shared on the device.
- Improved CI with parallel Windows tests and downloadable portable builds on main.
- Fixed game start sound playing on resume.
- Added sounds for picking up and returning blocks, tray refills, multi-line clears, pause, resume and new records.
- Added a return to menu button when paused.
- Added final score, previous best, new record, replay and menu buttons to Game Over.
- Added falling blocks, version and build number, YouTube and Discord links to the main menu.
- Improved Vietnamese labels and touch controls for menus.
