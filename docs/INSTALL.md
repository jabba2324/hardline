# Installing Hardline

[Releases](https://github.com/jabba2324/hardline/releases) have both clients for Linux
(x86-64) and macOS (Apple chips), the graphical client for Windows (x86-64), and the server
and index for Linux. On Linux and macOS the graphical client comes with `hardline-cli`, its
guide and the example bot, for playing against an AI.

**macOS:** unzip `hardline-macos-arm64.zip` and drag Hardline to Applications. It isn't
signed with an Apple certificate, so macOS blocks it the first time. Try to open it, then
choose Open Anyway in System Settings, Privacy & Security; or run
`xattr -dr com.apple.quarantine /Applications/Hardline.app`. The same goes for `hardline-cli`.

**Windows:** unzip `hardline-windows-x86_64.zip` and start `hardline.exe` in it; keep
`assets` beside it. It isn't signed, so Windows may warn about an unknown publisher the first
time: choose More info, then Run anyway. Hosting on your network makes Windows ask whether
Hardline may be reached from there; allow it for private networks. It needs Windows 10 or 11
and a graphics card with DirectX 12 or Vulkan. `hardline-cli` and the bot run in WSL: unpack
`hardline-cli-linux-x86_64.tar.gz` there. To join a match hosted on the same PC they need the
address that the lobby shows (`--server`), and the firewall has to let WSL in.

**Linux:** unpack an archive and run the program in it; keep `assets` beside `hardline`.
They need glibc 2.36 or later (Debian 12, Ubuntu 24.04), and the graphical client a
Wayland desktop and Vulkan.

## And then

- [Controls](https://github.com/jabba2324/hardline/blob/main/docs/CONTROLS.md) and [the rules of the game](https://github.com/jabba2324/hardline/blob/main/docs/GAME.md)
- [Playing alone, on your own network or on servers](https://github.com/jabba2324/hardline/blob/main/docs/HOSTING.md)
- [Playing from the command line](https://github.com/jabba2324/hardline/blob/main/docs/PLAYING.md), for AIs and scripts
