//! Pass Android events to GPUI's foreground executor, including while its surface is hidden.
use futures::{StreamExt, channel::mpsc};
use gpui::App;
use gpui_mobile::android::jni as bridge;
use jni::objects::JValue;
use state::{SessionState, Sonora};
use std::sync::{LazyLock, Mutex};
use std::time::Duration;

type Command = (i32, i64);
struct Commands {
    send: mpsc::UnboundedSender<Command>,
    receive: Mutex<Option<mpsc::UnboundedReceiver<Command>>>,
}
// A launcher shortcut can arrive before GPUI finishes initialization.
static COMMANDS: LazyLock<Commands> = LazyLock::new(|| {
    let (send, receive) = mpsc::unbounded();
    Commands {
        send,
        receive: Mutex::new(Some(receive)),
    }
});

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_sonora_android_PlaybackService_command(
    _env: *mut std::ffi::c_void,
    _class: *mut std::ffi::c_void,
    kind: i32,
    value: i64,
) {
    let _ = COMMANDS.send.unbounded_send((kind, value));
}

const CLASS: &str = "dev.sonora.android.PlaybackService";

fn browse(url: &str) {
    if bridge::with_env(|env| {
        let class = bridge::find_app_class(env, CLASS)?;
        let activity = bridge::activity(env)?;
        let uri = env.new_string(url).map_err(|e| e.to_string())?;
        env.call_static_method(
            class,
            jni::jni_str!("browse"),
            jni::jni_sig!("(Landroid/app/Activity;Ljava/lang/String;)V"),
            &[JValue::Object(&activity), JValue::Object(&uri)],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    })
    .is_err()
    {
        log::warn!("Could not open Spotify in the system browser");
    }
}

fn playlist_menu(cx: &App) -> Vec<state::Origin> {
    let library = Sonora::global(cx).library.read(cx);
    let mut names = Vec::new();
    let mut choices = Vec::new();
    for shelf in [state::Shelf::Streaming, state::Shelf::Local] {
        for list in library.state(shelf).playlists() {
            names.push(list.name.replace(['\n', '\r'], " "));
            choices.push(state::Origin::playlist(list.id.clone()).named(list.name.clone()));
        }
    }
    if bridge::with_env(|env| {
        let class = bridge::find_app_class(env, CLASS)?;
        let labels = env
            .new_string(names.join("\n"))
            .map_err(|e| e.to_string())?;
        env.call_static_method(
            class,
            jni::jni_str!("playlists"),
            jni::jni_sig!("(Ljava/lang/String;)V"),
            &[JValue::Object(&labels)],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    })
    .is_err()
    {
        log::warn!("Could not publish playlist choices");
    }
    choices
}

pub fn install(cx: &mut App) {
    let session = Sonora::global(cx).session.clone();
    let playback = Sonora::global(cx).playback.clone();
    let mut opened = false;
    cx.observe(&session, move |session, cx| {
        let SessionState::Authorizing(Some(music::SignInPrompt::Url(url))) =
            session.read(cx).state()
        else {
            opened = false;
            return;
        };
        if opened || !url.starts_with("https://accounts.spotify.com/authorize?") {
            return;
        }
        opened = true;
        browse(url);
    })
    .detach();

    // Android extrapolates the playhead from its timestamp. Republish on state
    // changes and seeks, without starting a service on every audio tick.
    let mut last = None;
    let mut previous_cover = None;
    let mut artwork_task = None;
    let mut generation = 0_i64;
    cx.observe(&playback, move |player, cx| {
        let player = player.read(cx);
        let track = player.track();
        let playing = player.wants_playing();
        let (position, total) = player.shown_time(cx);
        let key = track.map(|t| {
            (
                t.id.clone(),
                t.artists.clone(),
                t.cover.clone(),
                playing,
                total,
                player.seeks(),
                player.ends(),
            )
        });
        if last == key {
            return;
        }
        if last.is_none() && !playing {
            return;
        }
        last = key;
        let cover = track.and_then(|t| t.cover.clone());
        let changed = cover != previous_cover;
        if changed {
            generation += 1;
            previous_cover = cover.clone();
        }
        let (title, artist) = track
            .map(|t| (t.name.as_str(), t.artists.as_ref()))
            .unwrap_or_default();
        if bridge::with_env(|env| {
            let class = bridge::find_app_class(env, CLASS)?;
            let activity = bridge::activity(env)?;
            let title = env.new_string(title).map_err(|e| e.to_string())?;
            let artist = env.new_string(artist).map_err(|e| e.to_string())?;
            env.call_static_method(
                class,
                jni::jni_str!("publish"),
                jni::jni_sig!("(Landroid/app/Activity;Ljava/lang/String;Ljava/lang/String;JJZJ)V"),
                &[
                    JValue::Object(&activity),
                    JValue::Object(&title),
                    JValue::Object(&artist),
                    JValue::Long(position.as_millis() as i64),
                    JValue::Long(total.as_millis() as i64),
                    JValue::Bool(playing),
                    JValue::Long(generation),
                ],
            )
            .map_err(|e| e.to_string())?;
            Ok(())
        })
        .is_err()
        {
            log::warn!("Could not publish Android playback state");
        }
        if changed {
            // Drop the previous task on skip. Java also rejects a late result
            // that was already queued on its main thread.
            drop(artwork_task.take());
            if let Some(url) = cover {
                let bytes = ui::media_artwork(&url, cx);
                artwork_task = Some(cx.background_executor().spawn(async move {
                    let Ok(bytes) = bytes.await else { return };
                    if bytes.len() > 8 * 1024 * 1024 {
                        return;
                    }
                    if bridge::with_env(|env| {
                        let class = bridge::find_app_class(env, CLASS)?;
                        let data = env
                            .byte_array_from_slice(&bytes)
                            .map_err(|e| e.to_string())?;
                        env.call_static_method(
                            class,
                            jni::jni_str!("artwork"),
                            jni::jni_sig!("(J[B)V"),
                            &[JValue::Long(generation), JValue::Object(&data)],
                        )
                        .map_err(|e| e.to_string())?;
                        Ok(())
                    })
                    .is_err()
                    {
                        log::warn!("Could not publish Android cover");
                    }
                }));
            }
        }
    })
    .detach();
    let Some(mut commands) = COMMANDS.receive.lock().unwrap().take() else {
        return;
    };
    cx.spawn(async move |cx| {
        let mut choices = Vec::new();
        while let Some((kind, value)) = commands.next().await {
            if kind == 0 {
                session.update(cx, |s, cx| {
                    if let SessionState::Authorizing(Some(music::SignInPrompt::Url(url))) =
                        s.state()
                        && url.starts_with("https://accounts.spotify.com/authorize?")
                    {
                        if value == 1 {
                            s.cancel_sign_in(cx)
                        } else {
                            browse(url)
                        }
                    } else if value == 0 {
                        s.sign_in("spotify", music::SignIn::Default, cx)
                    }
                });
                continue;
            }
            if kind == 6 {
                choices = cx.update(|cx| playlist_menu(cx));
                continue;
            }
            playback.update(cx, |p, cx| match kind {
                1 => p.resume(cx),
                2 => p.pause(cx),
                3 => p.next(cx),
                4 => p.previous(cx),
                5 if value >= 0 => p.seek(Duration::from_millis(value as u64), cx),
                7 if value >= 0 => {
                    if let Some(origin) = choices.get(value as usize) {
                        p.play_origin(origin.clone(), cx)
                    }
                }
                8 => {
                    let app = Sonora::global(cx);
                    let shelf = app.session.read(cx).primary_shelf();
                    let tracks = app.library.read(cx).state(shelf).tracks().to_vec();
                    if !tracks.is_empty() {
                        p.start_any(tracks, None, cx);
                    }
                }
                _ => {}
            });
        }
    })
    .detach();
}
