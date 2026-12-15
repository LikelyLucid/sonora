package dev.sonora.android;

import android.app.*;
import android.content.*;
import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.media.*;
import android.media.session.*;
import android.net.Uri;
import android.os.*;
import android.util.Log;
import android.widget.Toast;
import dev.gpui.mobile.GpuiInputActivity;

/** Android owns the media surface. Sonora's shared player owns the queue and audio. */
public final class PlaybackService extends Service {
    private static final String CHANNEL = "playback";
    private static final int ID = 18;
    private static final int CONNECT = 0, PLAY = 1, PAUSE = 2, NEXT = 3, PREVIOUS = 4, SEEK = 5;
    static native void command(int action, long value);
    private static PlaybackService current;
    // The main thread may receive Pause before Android delivers the initial service start.
    private static Intent latest;
    private final Handler handler = new Handler(Looper.getMainLooper());
    private final Runnable expire = () -> stopSelf();
    private MediaSession session;
    private static long coverGeneration;
    private static Bitmap cover;
    private long metadataGeneration;
    private MediaMetadata.Builder metadata;

    // Called on a Rust worker. Decode a bounded thumbnail off the UI thread.
    public static void artwork(long generation, byte[] bytes) {
        BitmapFactory.Options options = new BitmapFactory.Options();
        options.inJustDecodeBounds = true;
        BitmapFactory.decodeByteArray(bytes, 0, bytes.length, options);
        int edge = Math.max(options.outWidth, options.outHeight);
        if (edge <= 0) return;
        options.inJustDecodeBounds = false;
        options.inSampleSize = 1;
        while (edge / options.inSampleSize > 512) options.inSampleSize *= 2;
        Bitmap image = BitmapFactory.decodeByteArray(bytes, 0, bytes.length, options);
        if (image == null) return;
        new Handler(Looper.getMainLooper()).post(() -> {
            if (generation != coverGeneration) return;
            cover = image;
            if (current != null && current.metadata != null && current.metadataGeneration == generation)
                current.session.setMetadata(current.metadata.putBitmap(MediaMetadata.METADATA_KEY_ALBUM_ART, image).build());
        });
    }
    private PendingIntent open;
    private AudioFocusRequest focus;
    private AudioManager audio;
    private boolean focused;

    private PlayerPill pill;
    private static boolean appVisible, browsing;
    public static void refreshPill() {
        appVisible = true;
        browsing = false;
        if (current != null) current.pill.hide();
    }
    public static void background() {
        appVisible = false;
        if (current != null && !browsing) current.pill.show();
    }
    public static void playlists(String names) {
        new Handler(Looper.getMainLooper()).post(() -> {
            if (current != null) current.pill.playlists(names);
        });
    }

    public static void handleLink(Activity activity, Intent intent) {
        if (Intent.ACTION_VIEW.equals(intent.getAction()) && "sonora://player/pill".equals(intent.getDataString())
                && (intent.getFlags() & Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY) == 0) {
            PlayerPill.configure(activity);
            return;
        }
        if (!Intent.ACTION_VIEW.equals(intent.getAction())
                || !"sonora://connect/spotify".equals(intent.getDataString())
                || (intent.getFlags() & Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY) != 0) return;
        new AlertDialog.Builder(activity)
            .setTitle(R.string.connect_spotify)
            .setMessage("Continue to Spotify in your browser to sign in to Sonora?")
            .setNegativeButton(android.R.string.cancel, (dialog, which) -> command(CONNECT, 1))
            .setPositiveButton(android.R.string.ok, (dialog, which) -> command(CONNECT, 0))
            .show();
    }

    public static void browse(Activity activity, String url) {
        Uri uri = Uri.parse(url);
        if (!"https".equals(uri.getScheme()) || !"accounts.spotify.com".equals(uri.getHost())
                || !"/authorize".equals(uri.getPath())) return;
        activity.runOnUiThread(() -> {
            try {
                browsing = true;
                activity.startActivity(new Intent(Intent.ACTION_VIEW, uri)
                    .addCategory(Intent.CATEGORY_BROWSABLE));
            } catch (ActivityNotFoundException error) {
                Toast.makeText(activity, "Install a browser to sign in to Spotify", Toast.LENGTH_LONG).show();
            }
        });
    }

    public static void publish(Activity activity, String title, String artist,
                               long position, long duration, boolean playing, long generation) {
        activity.runOnUiThread(() -> {
            if (generation != coverGeneration) {
                coverGeneration = generation;
                cover = null;
            }
            Intent update = new Intent(activity, PlaybackService.class)
                .putExtra("generation", generation)
                .putExtra("title", title).putExtra("artist", artist).putExtra("position", position)
                .putExtra("duration", duration).putExtra("playing", playing);
            latest = update;
            if (playing) {
                try {
                    activity.startForegroundService(update);
                } catch (IllegalStateException error) {
                    Log.w("Sonora", "Android denied background playback startup");
                    command(PAUSE, 0);
                }
            } else if (current != null) {
                current.update(update);
            }
        });
    }

    @Override public IBinder onBind(Intent intent) { return null; }

    @Override public void onCreate() {
        super.onCreate();
        pill = new PlayerPill(this);
        current = this;
        getSystemService(NotificationManager.class).createNotificationChannel(
            new NotificationChannel(CHANNEL, getString(R.string.playback), NotificationManager.IMPORTANCE_LOW));
        open = PendingIntent.getActivity(this, 0, new Intent(this, GpuiInputActivity.class),
            PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
        session = new MediaSession(this, "Sonora");
        session.setSessionActivity(open);
        session.setCallback(new MediaSession.Callback() {
            @Override public void onPlay() { command(PLAY, 0); }
            @Override public void onPause() { command(PAUSE, 0); }
            @Override public void onStop() { command(PAUSE, 0); stopSelf(); }
            @Override public void onSkipToNext() { command(NEXT, 0); }
            @Override public void onSkipToPrevious() { command(PREVIOUS, 0); }
            @Override public void onSeekTo(long position) { command(SEEK, position); }
        });
        session.setActive(true);
        audio = getSystemService(AudioManager.class);
        focus = new AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN)
            .setAudioAttributes(new AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_MEDIA)
                .setContentType(AudioAttributes.CONTENT_TYPE_MUSIC).build())
            .setOnAudioFocusChangeListener(change -> {
                if (change == AudioManager.AUDIOFOCUS_LOSS || change == AudioManager.AUDIOFOCUS_LOSS_TRANSIENT)
                    command(PAUSE, 0);
            }).build();
    }

    @Override public int onStartCommand(Intent intent, int flags, int id) {
        if ("transport".equals(intent.getAction())) {
            if (latest != null) update(intent);
            else stopSelf();
        } else {
            update(intent);
            if (latest != null && !latest.getBooleanExtra("playing", false)) update(latest);
        }
        return START_NOT_STICKY;
    }

    private Notification.Action action(int icon, int label, int code) {
        Intent intent = new Intent(this, PlaybackService.class).setAction("transport").putExtra("code", code);
        return new Notification.Action.Builder(icon, getString(label),
            PendingIntent.getService(this, code, intent, PendingIntent.FLAG_IMMUTABLE)).build();
    }

    private void update(Intent intent) {
        if ("transport".equals(intent.getAction())) {
            int code = intent.getIntExtra("code", -1);
            if (code >= PLAY && code <= PREVIOUS) command(code, 0);
            if (session.getController().getMetadata() == null) stopSelf();
            return;
        }
        handler.removeCallbacks(expire);
        String title = intent.getStringExtra("title"), artist = intent.getStringExtra("artist");
        boolean playing = intent.getBooleanExtra("playing", false);
        long duration = intent.getLongExtra("duration", 0);
        if (title == null || (title.isEmpty() && !playing)) { stopSelf(); return; }
        metadataGeneration = intent.getLongExtra("generation", 0);
        metadata = new MediaMetadata.Builder()
            .putString(MediaMetadata.METADATA_KEY_TITLE, title)
            .putString(MediaMetadata.METADATA_KEY_ARTIST, artist)
            .putLong(MediaMetadata.METADATA_KEY_DURATION, duration);
        if (metadataGeneration == coverGeneration && cover != null)
            metadata.putBitmap(MediaMetadata.METADATA_KEY_ALBUM_ART, cover);
        session.setMetadata(metadata.build());
        session.setPlaybackState(new PlaybackState.Builder()
            .setActions(PlaybackState.ACTION_PLAY | PlaybackState.ACTION_PAUSE | PlaybackState.ACTION_PLAY_PAUSE
                | PlaybackState.ACTION_SKIP_TO_NEXT | PlaybackState.ACTION_SKIP_TO_PREVIOUS
                | (duration > 0 ? PlaybackState.ACTION_SEEK_TO : 0))
            .setState(playing ? PlaybackState.STATE_PLAYING : PlaybackState.STATE_PAUSED,
                intent.getLongExtra("position", 0), playing ? 1f : 0f).build());
        pill.update(title, artist, playing, intent.getLongExtra("position", 0), duration);
        if (!appVisible && !browsing) pill.show();
        Notification notification = new Notification.Builder(this, CHANNEL)
            .setSmallIcon(android.R.drawable.ic_media_play).setContentTitle(title).setContentText(artist)
            .setContentIntent(open).setOngoing(playing).setOnlyAlertOnce(true).setShowWhen(false)
            .setVisibility(Notification.VISIBILITY_PUBLIC).setCategory(Notification.CATEGORY_TRANSPORT)
            .addAction(action(android.R.drawable.ic_media_previous, R.string.previous, PREVIOUS))
            .addAction(playing ? action(android.R.drawable.ic_media_pause, R.string.pause, PAUSE)
                : action(android.R.drawable.ic_media_play, R.string.play, PLAY))
            .addAction(action(android.R.drawable.ic_media_next, R.string.next, NEXT))
            .setStyle(new Notification.MediaStyle().setMediaSession(session.getSessionToken())
                .setShowActionsInCompactView(0, 1, 2)).build();
        if (playing) {
            startForeground(ID, notification);
            if (!focused) focused = audio.requestAudioFocus(focus) == AudioManager.AUDIOFOCUS_REQUEST_GRANTED;
            if (!focused) command(PAUSE, 0);
        } else {
            if (focused) audio.abandonAudioFocusRequest(focus);
            focused = false;
            getSystemService(NotificationManager.class).notify(ID, notification);
            handler.postDelayed(expire, 300000);
        }
    }

    @Override public void onDestroy() {
        handler.removeCallbacks(expire);
        pill.hide();
        current = null;
        latest = null;
        session.release();
        if (focused) audio.abandonAudioFocusRequest(focus);
        stopForeground(STOP_FOREGROUND_REMOVE);
        super.onDestroy();
    }
}
