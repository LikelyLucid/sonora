# gpui-mobile (Sonora patch)

Vendored from [itsbalamurali/gpui-mobile](https://github.com/itsbalamurali/gpui-mobile) at commit
`391d8b5bf9803020cf6eba09c5d0758d21fd17f5`, dual-licensed GPL-3.0-or-later / AGPL-3.0-or-later /
Apache-2.0 (see the LICENSE files in this folder).

Sonora patches it in two ways:

- `gpui` and `gpui_wgpu` point at the `sonorahq/gpui` fork at the same rev the desktop app uses,
  so the Android app runs the exact same GPUI and wgpu renderer as the desktop.
- The handful of Platform / PlatformAtlas methods the fork adds over the upstream snapshot are
  stubbed on Android (`show_cursor`, atlas invalidation and texture byte accounting).

Keeping this as a local crate (rather than a crates.io dependency) is what lets the Android
binary link Sonora's own `ui`, `views` and `state` crates unchanged.
