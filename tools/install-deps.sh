#!/bin/sh
# System packages Hardline needs on Fedora (run with sudo):
#   alsa-lib-devel       audio
#   systemd-devel        libudev, gamepad input
#   wayland-devel        native Wayland windows
#   libxkbcommon-devel   keyboard handling on Wayland
set -e
dnf install -y alsa-lib-devel systemd-devel wayland-devel libxkbcommon-devel
