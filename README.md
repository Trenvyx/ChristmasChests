# ChristmasChests

<img src="assets/icon.png" width="128" alt="ChristmasChests icon">

Applies Christmas present textures to chests, large chests and trapped chests from 24 to 26 December, based on the device date. For Minecraft Bedrock 1.26.70.3 and 1.26.71.1 (Android arm64, LeviLauncher).

## Install
Download `ChristmasChests.mcmod` from Releases and import it in LeviLauncher.

## Build

All commands run from the repository root.

### Android (Termux)
    pkg upgrade -y && pkg install -y git rust zip
    cargo build --release
    bash scripts/package.sh target/release/libchristmaschests.so

### Linux and macOS
Install Rust (rustup) and Android NDK r27c, then set `ANDROID_NDK_HOME` to the NDK folder.

    rustup target add aarch64-linux-android
    cargo install cargo-ndk
    cargo ndk -t arm64-v8a build --release
    bash scripts/package.sh target/aarch64-linux-android/release/libchristmaschests.so

### Windows (PowerShell)
Install Rust (rustup) and Android NDK r27c.

    $env:ANDROID_NDK_HOME = "C:\path\to\android-ndk-r27c"
    rustup target add aarch64-linux-android
    cargo install cargo-ndk
    cargo ndk -t arm64-v8a build --release
    Compress-Archive -Force -Path manifest.json, assets\icon.png, target\aarch64-linux-android\release\libchristmaschests.so -DestinationPath ChristmasChests.zip
    Move-Item -Force ChristmasChests.zip ChristmasChests.mcmod

### GitHub Actions
Push a tag such as `v1.0.0`. The workflow builds the mod and attaches it to a release.

## Credits
Chest textures are © Mojang AB and are not covered by the MIT license. This project is not affiliated with or endorsed by Mojang or Microsoft.
