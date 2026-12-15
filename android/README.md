# Sonora for Android

Android launches the same Rust `views::Root` as desktop. The library, track table,
player, settings cards and navigation come from the workspace's `views`, `ui`,
`router` and `state` crates. Changes to those components reach both platforms on
rebuild. The Android entry point still owns startup, provider registration, paths
and defaults, so changes to desktop startup need separate review.

The vendored [GPUI backend](gpui-mobile/PATCH.md) connects the native Android
activity to Sonora's GPUI fork. The root respects system insets. Android keeps the desktop
toolbar and column headers out of the song list. Open **More** for settings,
account and page tools. First launch selects Songs, dark mode and **Compact,
no art**. Change row style in **More → Settings → Appearance → Row height**.

## Touch and window sizes

Tap a song to play it or hold it for track actions. Swipe vertically to scroll.
Tap the heart at the right edge to change a favourite without starting playback.
A mouse keeps the desktop selection and double-click behavior.

Artwork rows show the artist and duration under the title. **Compact, no art**
keeps the title and artist on one line. Track rows are at least 48 dp tall.
Playlist actions sit under the cover and metadata. Open the playlist ellipsis
menu for downloads.

On narrow windows, tap Library once to open the drawer. Tap the mini-player
cover to expand the shared fullscreen player. Back returns to the list.
From 600 dp the desktop sidebar can appear as a rail with More under the
ellipsis. Close Now Playing with the × and reopen it from the mini-player.

With at least 800 × 460 dp available, Now Playing sits beside the library.
It uses the desktop artwork, favorite button, timeline and transport. AndroidX
WindowManager reports separating folds. The larger unobstructed pane holds
the workspace (left or top on a tie), and the second pane takes Now Playing
if it has at least 260 × 300 dp. The layout follows folds, rotation, resizing
and density changes.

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

## Spotify and Android media controls

Long-press the Sonora launcher icon and choose **Connect Spotify**, or open
`sonora://connect/spotify` on the device. Confirm the prompt. Sonora starts its
shared OAuth flow and opens Spotify in the browser. Keep the app running and
finish in the same device's browser. The callback uses the device's loopback
address and a fresh PKCE challenge and state. Return to Sonora after confirmation.
Do not paste callback URLs or authorization codes into chat. The app restores
the selected account on launch and keeps new grants in private internal storage.

Starting playback publishes a media session and foreground playback notification.
Android can show the title, artist, position and transport controls on its lock
screen according to the device's privacy settings. Pausing for five minutes
retires the service. The shared Rust player owns the queue.

This is an experimental build. New installs start in local mode. Streaming
after account approval still needs a live-account test. System-wide MediaStore
import is outside the verified path. Uninstalling can remove the music directory.

If you close the browser, choose **Connect Spotify** again to reopen the
pending request. Cancel the prompt to discard it and start a fresh request.

## Optional floating player

Long-press the launcher icon and choose **Player pill** (or open
`sonora://player/pill`). Choose **Enable**, grant Sonora permission to
display over other apps, then return to Sonora. Play a track and go Home.
Tap the title to expand, drag the timeline to seek, or choose **Playlists**
to switch playback. Tap outside to collapse. Use the shortcut again to
disable the player. The overlay permission can also be revoked in Settings.

The pill uses an Android application overlay below the status bar. ColorOS
controls the system Live Alerts area. This build does not register as an
OPPO Live Alerts provider. Some apps and secure screens suppress overlays.

## Touch playback

Swipe left or right on the mini-player, full-screen artwork or wide-screen
Now Playing cover to skip forward or go back. Swipe up on the mini-player
to expand and down on full-screen artwork to return. Short drags spring
back without changing tracks. Compact song rows stay text-only.

On wide screens, close Now Playing with the X. The mini-player replaces it
and its rightmost panel button restores it. This choice lasts through size
changes during the current app session. The shared desktop HTTP client
loads and caches artwork, including thumbnails for Android's media session.
