//! Sonora for Android: the desktop app's own state, UI components and views on GPUI.
//!
//! The Android host only supplies the platform entry point, Android paths and a few mobile-first
//! defaults. Everything drawn and every rule about listening comes from the same crates the
//! desktop binary uses: `state::init`, `views::Root`, `ui`, `router`, `i18n`, `icons` and all
//! providers and lyrics sources.

#[cfg(target_os = "android")]
mod assets;
// Use the desktop image loader, including its shared requests and disk cache.
#[cfg(target_os = "android")]
#[path = "../../sonora/src/http.rs"]
mod http;
#[cfg(target_os = "android")]
mod system;

#[cfg(target_os = "android")]
mod android {
    use std::path::PathBuf;
    use std::sync::Arc;

    use gpui::{AppContext as _, Application, WindowBounds, WindowOptions, px, size};
    use gpui_mobile::android::jni;
    use music::{LyricsProvider, MusicProvider};
    use state::Sonora;
    use ui::ActiveTheme as _;

    use crate::assets::Assets;

    fn thumbnail_at(cover: &str, edge: u32) -> Option<String> {
        [
            spotify::SpotifyProvider::thumbnail_at as fn(&str, u32) -> Option<String>,
            apple::AppleProvider::thumbnail_at,
            youtube::YouTubeProvider::thumbnail_at,
            tidal::TidalProvider::thumbnail_at,
            deezer::DeezerProvider::thumbnail_at,
            jellyfin::JellyfinProvider::thumbnail_at,
            plex::PlexProvider::thumbnail_at,
            subsonic::SubsonicProvider::thumbnail_at,
        ]
        .into_iter()
        .find_map(|thumbnail| thumbnail(cover, edge))
    }

    /// Entry point invoked by `android-activity` on the native thread.
    pub fn run(android_app: android_activity::AndroidApp) {
        // reqwest is built without a bundled crypto provider, as on desktop.
        let _ = rustls::crypto::ring::default_provider().install_default();
        android_logger::init_once(
            android_logger::Config::default()
                .with_max_level(log::LevelFilter::Info)
                .with_tag("sonora-android"),
        );
        jni::install_panic_hook();

        let _platform = jni::init_platform(&android_app);

        // The app's own external files folder holds both the library and desktop's config/cache
        // layout. `dirs` reads HOME on Android, so state, storage and the artwork cache put
        // their files under this folder with no desktop path assumptions.
        let root = android_app
            .external_data_path()
            .or_else(|| android_app.internal_data_path())
            .unwrap_or_else(|| PathBuf::from("/data/local/tmp/sonora"));
        let home = root.join("home");
        let music_dir = root.join("Music");
        for folder in [&home, &music_dir] {
            if let Err(error) = std::fs::create_dir_all(folder) {
                log::warn!("android: cannot create {}: {error}", folder.display());
            }
        }
        // SAFETY: called before any other thread is started in this process.
        unsafe {
            std::env::set_var("HOME", &home);
            std::env::set_var("XDG_CONFIG_HOME", home.join(".config"));
            // Refresh grants belong on internal storage, outside shared media.
            let private = android_app
                .internal_data_path()
                .expect("Android private files directory");
            std::env::set_var("XDG_DATA_HOME", private.join("data"));
            std::env::set_var("XDG_CACHE_HOME", home.join(".cache"));
        }

        let Some(shared) = jni::shared_platform() else {
            log::error!("android: no platform after init");
            return;
        };

        let io = match state::Io::new() {
            Ok(io) => io,
            Err(error) => {
                log::error!("android: cannot start runtime: {error:#}");
                return;
            }
        };
        Application::with_platform(shared.into_rc())
            .with_http_client(Arc::new(crate::http::Client::new(io.handle())))
            .with_assets(Assets)
            .run(move |cx| {
                if let Err(error) = Assets.load_fonts(cx) {
                    log::error!("android: cannot load bundled fonts: {error:#}");
                }

                // Preserve the library and queue of existing installs while account
                // grants use the internal XDG data directory.
                let database = storage::Database::at(home.join(".local/share/sonora/state.sqlite"));
                let spotify = Arc::new(
                    spotify::SpotifyProvider::from_env().with_browser_confirmation(|| {
                        i18n::t!("login-browser-confirmed").to_string()
                    }),
                );
                let providers: Vec<Arc<dyn MusicProvider>> = vec![
                    Arc::new(youtube::YouTubeProvider::new()),
                    spotify.clone(),
                    Arc::new(apple::AppleProvider::new()),
                    Arc::new(tidal::TidalProvider::new()),
                    Arc::new(deezer::DeezerProvider::new()),
                    Arc::new(jellyfin::JellyfinProvider::new()),
                    Arc::new(plex::PlexProvider::new()),
                    Arc::new(subsonic::SubsonicProvider::new()),
                    Arc::new(soundcloud::SoundCloudProvider::new()),
                ];
                let local_provider: Arc<dyn MusicProvider> = Arc::new(local::LocalProvider::new(
                    dirs::cache_dir()
                        .unwrap_or_else(std::env::temp_dir)
                        .join("sonora"),
                    database.clone(),
                    storage::Cache::standard(),
                ));
                let lyrics_http = music::tls::client();
                let lyrics: Vec<Arc<dyn LyricsProvider>> = vec![
                    Arc::new(local::LocalLyrics),
                    Arc::new(subsonic::SubsonicLyrics::new()),
                    Arc::new(jellyfin::JellyfinLyrics::new()),
                    Arc::new(plex::PlexLyrics::new()),
                    Arc::new(spotify.lyrics()),
                    Arc::new(youtube::YouTubeLyrics::new()),
                    Arc::new(lyric_sources::lrcred::LrcRed::new(lyrics_http.clone())),
                    Arc::new(lyric_sources::unison::Unison::new(lyrics_http.clone())),
                    Arc::new(lyric_sources::lrclib::LrcLib::new(lyrics_http.clone())),
                    Arc::new(lyric_sources::kugou::Kugou::new(lyrics_http.clone())),
                    Arc::new(lyric_sources::netease::NetEase::new(lyrics_http)),
                ];
                state::init(cx, io, database, providers, local_provider, lyrics);

                // First run: land on Songs with the Android-first compact no-art rows. Every
                // later launch keeps whatever the listener chose in the desktop Settings UI.
                let config_dir = dirs::config_dir()
                    .unwrap_or_else(|| home.join(".config"))
                    .join("sonora");
                let marker = config_dir.join(".android-ready");
                let first_run = !marker.exists();
                let settings = Sonora::global(cx).settings.clone();
                if first_run {
                    settings.update(cx, |settings, cx| {
                        settings.set_startup("songs", cx);
                        settings.set_row_size(ui::RowSize::CompactNoArt, cx);
                        settings.set_theme("dark", cx);
                    });
                    if let Err(error) = std::fs::write(&marker, b"1\n") {
                        log::warn!("android: cannot mark first run: {error}");
                    }
                }

                let startup = Sonora::global(cx).settings.read(cx).startup().to_owned();
                let start = router::Screen::from_id(&startup)
                    .unwrap_or(router::Screen::Songs)
                    .destination();
                router::init(start, cx);

                let (look, overrides, language, pack, stillness, pace, remembered) = {
                    let settings = Sonora::global(cx).settings.read(cx);
                    (
                        settings.look(),
                        settings.theme_overrides(),
                        settings.language().to_owned(),
                        settings.icons().to_owned(),
                        settings.stillness(),
                        settings.pace(),
                        settings.system_theme(),
                    )
                };
                i18n::set(i18n::resolve(&language));
                icons::set(&pack);
                ui::motion::apply(stillness, pace, cx);
                ui::refresh_primary_paste(cx);
                ui::ThemeKind::assume(remembered);
                ui::Theme::init(look, &overrides, cx);
                ui::set_artwork_variants(thumbnail_at, cx);

                let opening = cx.open_window(
                    WindowOptions {
                        window_bounds: Some(WindowBounds::Windowed(gpui::Bounds::centered(
                            None,
                            size(px(400.), px(800.)),
                            cx,
                        ))),
                        ..Default::default()
                    },
                    |window, cx| {
                        window.set_rem_size(cx.theme().font_size);
                        let Sonora {
                            session,
                            library,
                            playback,
                            queue,
                            ..
                        } = Sonora::global(cx);
                        let (session, library, playback, queue) = (
                            session.clone(),
                            library.clone(),
                            playback.clone(),
                            queue.clone(),
                        );
                        cx.new(|cx| {
                            views::Root::new(session, library, playback, queue, window, cx)
                                .with_companion(jni::companion_bounds, cx)
                        })
                    },
                );
                cx.spawn(async move |_| {
                    if let Err(error) = opening.await {
                        log::error!("android: cannot open the GPUI window: {error:#}");
                    }
                })
                .detach();

                // The local music folder is the first Android source until a streaming account
                // is signed in, and the same session/library/playback entities the desktop uses
                // scan it and update every screen.
                let session = Sonora::global(cx).session.clone();
                crate::system::install(cx);
                let fresh = session.read(cx).local_paths().is_empty();
                session.update(cx, |session, cx| {
                    if fresh {
                        session.add_local_folder(music_dir.clone(), cx);
                    }
                    if session.provider_slug().is_some() && !session.local_only() {
                        session.restore(cx);
                    } else {
                        session.use_local(cx);
                    }
                });

                cx.activate(true);
            });
    }
}

// NativeActivity starts the Rust thread in super.onCreate. Install the system trust
// manager first, using the application context so activity recreation is safe.
#[cfg(target_os = "android")]
#[jni::jni_mangle("dev.gpui.mobile.GpuiInputActivity")]
pub fn init<'a>(
    mut env: jni::EnvUnowned<'a>,
    _class: jni::objects::JClass<'a>,
    context: jni::objects::JObject<'a>,
) {
    env.with_env(|env| rustls_platform_verifier::android::init_with_env(env, context))
        .resolve::<jni::errors::ThrowRuntimeExAndDefault>();
}

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
fn android_main(app: android_activity::AndroidApp) {
    android::run(app);
}

/// A tiny host-side smoke check so the workspace compiles this crate off-device too.
#[cfg(not(target_os = "android"))]
#[allow(dead_code)]
fn desktop_components_are_linked() {
    let _ = std::any::type_name::<state::Sonora>();
    let _ = std::any::type_name::<views::Root>();
    let _ = std::any::type_name::<ui::RowSize>();
    let _ = std::any::type_name::<router::Destination>();
}
