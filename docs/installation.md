# 404 Connect — Build, Installation & Packaging Guide

## Dependencies
### Kali Linux / Debian
```bash
sudo apt install cargo rustc cmake g++ qt6-base-dev pkg-config libsqlite3-dev libdbus-1-dev dpkg-dev
```
Optional KDE Plasma 6 runtime integration:
```bash
sudo apt install plasma-desktop dolphin qt6-declarative-dev qml6-module-org-kde-kirigami2
```

### 404OS / Arch Linux
```bash
sudo pacman -S rust cmake gcc pkgconf sqlite dbus qt6-base plasma-desktop dolphin kirigami
```

## Build from Source
```bash
cargo build --release -p connect-daemon -p connect-mpris
cmake -S desktop -B desktop/build -DCMAKE_BUILD_TYPE=Release
cmake --build desktop/build -j$(nproc)
```

## User-Space Installation (Non-System)
```bash
./packaging/scripts/install-user.sh
systemctl --user daemon-reload
systemctl --user enable --now 404-connectd.service
404-connect-mpris &
404-connect-tray &
```
To remove user-space files:
```bash
./packaging/scripts/uninstall-user.sh
```

## Debian / Kali `.deb` Packaging
Generates a `.deb` under `packaging/out/` without modifying host system directories:
```bash
chmod +x packaging/debian/build-deb.sh
./packaging/debian/build-deb.sh
```
Install package when desired:
```bash
sudo apt install ./packaging/out/404-connect_0.4.0-1_amd64.deb
```

## 404OS / Arch `PKGBUILD` Packaging
```bash
cd packaging/arch
makepkg -s
# Install when ready:
# sudo pacman -U 404-connect-0.4.0-1-x86_64.pkg.tar.zst
```
