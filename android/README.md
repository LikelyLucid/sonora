# Sonora for Android

Android launches the same Rust `views::Root` as desktop. The library, track table,
player, settings cards and navigation come from the workspace's `views`, `ui`,
`router` and `state` crates. Changes to those components reach both platforms on
rebuild. The Android entry point still owns startup, provider registration, paths
and defaults, so changes to desktop startup need separate review.

The vendored [GPUI backend](gpui-mobile/PATCH.md) connects the native Android
activity to Sonora's GPUI fork. The root respects system insets. Android uses
smaller page margins and covers, less space above collection headers and a taller
toolbar. First launch selects Songs, dark mode and **Compact, no art**. Change
row style in **Settings → Appearance → Row height**.

## Touch and window sizes

Tap a song once to play it. Swiping the table scrolls it. Track rows have at
least 48 dp of height, including in Compact, no art. A mouse keeps the desktop
selection and double-click behavior.

Navigation follows the available width after system insets and any open side
panel. Below 600 dp the sidebar opens over the page. From 600 dp it can appear
as an icon rail, and from 840 dp it expands when the content still fits. The
sidebar toggle and saved rail preference still apply. A wide library can show
track metadata and additional player controls. Songs keeps its heading and
playback actions on one line. The library's sliders button combines the desktop
filter and sort items when both are available.

AndroidX WindowManager reports folding features. A flat, continuous display
uses the full available area. When a hinge separates the screen, the app uses
the larger unobstructed pane (the left or top pane on a tie). This keeps each
track and the player together. When a track is loaded, the other pane shows its
artwork, title and artist if at least 180 × 200 dp is available. The layout updates
when a fold, rotation, window resize or density change arrives.

## Build and run

Install JDK 17, Android SDK platform 34 and build tools 34, NDK 27, libclang,
Rust via rustup and cargo-ndk. Set ANDROID_HOME if the SDK is outside ~/android-sdk.
Run from the repository root.

```sh
cargo install cargo-ndk
android/build.sh
adb install -r android/app/build/outputs/apk/debug/app-debug.apk
adb shell am start -n dev.sonora.android/dev.gpui.mobile.GpuiInputActivity
```

Use `ANDROID_TARGETS=x86_64 android/build.sh` for an x86 emulator or
`ANDROID_TARGETS=arm64-v8a android/build.sh` for a 64-bit ARM phone.
The default requests both. Release APKs need signing.

## Local music

Launch once to create the app's Music directory. Copy tracks there and restart
the app to load the local library.

```sh
adb push song.mp3 /sdcard/Android/data/dev.sonora.android/files/Music/
adb shell am force-stop dev.sonora.android
adb shell am start -n dev.sonora.android/dev.gpui.mobile.GpuiInputActivity
```

This is an experimental build. It starts in local mode. System-wide MediaStore
import, background media controls and streaming account flows are outside the
verified local-library path. Uninstalling the app can remove its music directory.
