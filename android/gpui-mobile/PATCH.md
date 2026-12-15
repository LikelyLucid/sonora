# gpui-mobile (Sonora patch)

Vendored from [itsbalamurali/gpui-mobile](https://github.com/itsbalamurali/gpui-mobile) at commit
`391d8b5bf9803020cf6eba09c5d0758d21fd17f5`, dual-licensed GPL-3.0-or-later / AGPL-3.0-or-later /
Apache-2.0 (see the LICENSE files in this folder).

Sonora carries the following changes.

- `gpui` and `gpui_wgpu` point at the `sonorahq/gpui` fork at the same rev the desktop app uses,
  so the Android app runs the exact same GPUI and wgpu renderer as the desktop.
- The handful of Platform / PlatformAtlas methods the fork adds over the upstream snapshot are
  stubbed on Android (`show_cursor`, atlas invalidation and texture byte accounting).
- The activity initializes the Android certificate verifier, observes separating folds
  through AndroidX WindowManager and backgrounds the task when Back reaches the activity.
- The native loop combines the fold bounds with system insets and updates GPUI's scale
  when a configuration change alters the logical size of the display. It exposes the
  remaining pane as logical bounds clipped to the system content area.
- Gradle packages the input activity and platform view helper directly from this tree.
