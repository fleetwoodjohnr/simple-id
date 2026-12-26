**New in 0.3.2:**

- Fixed: exporting a report always failed with "Choose a new filename in a writable folder".
- The Save dialog for reports is now your desktop's own, so it follows the file
  manager you chose, such as Simple Files 0.2. It needs `xdg-desktop-portal`, which nearly every
  desktop has; without it, `zenity` is used if installed.

**New in 0.3.0:**

Simple ID (formerly written Simple-ID) now searches much more widely.

- **Web and news search** for profiles, obituaries, court stories and directory pages. Add a free
  Tavily key in Settings; without one it uses Bing's feed, which often finds nothing.
- **State records** from CO, CT, DE, IL, NY, OR, TX and WA: licences, business officers and agents,
  New York medical conduct actions and King County bookings.
- **Social name search** on Bluesky, Mastodon and Stack Overflow.
- **Guessed usernames** made from the name and email address, checked on several hundred sites. Searches
  take a few minutes longer.
- **EnformionGO** people search with your own account, for addresses, phones and relatives. Its results
  are not saved or exported.
- More people-search links.

Simple ID is not a consumer reporting agency; do not use results for employment, housing, credit or
insurance decisions.

### Downloads

Linux only: RPM, DEB or AppImage for x86_64 or ARM64.

Versions 0.2.0 and later update themselves from Settings → Updates. From 0.1.0, install by hand.
