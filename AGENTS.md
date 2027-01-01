For live Android testing, follow the [android-emulator skill](.agents/skills/android-emulator/SKILL.md).
Use its disposable Nix emulator and scoped ADB session to exercise the changed
behavior. Report what you observed and any checks that still need a handheld.

For this user's changes, build and install the updated Android app on the
connected Retroid after each change, and verify the launch. Preserve the
original installation and its data when signing keys differ by using the
local development package. If KiraKira was already the default Home,
select the development package as Home so the updated launcher is used.
