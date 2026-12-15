package dev.sonora.android;

import android.app.*;
import android.content.*;
import android.graphics.*;
import android.graphics.drawable.GradientDrawable;
import android.net.Uri;
import android.os.*;
import android.provider.Settings;
import android.text.TextUtils;
import android.view.*;
import android.widget.*;
import java.util.Locale;

/** A small, opt-in overlay below the system bar. It never takes keyboard focus. */
final class PlayerPill {
    private static final String ENABLED = "floatingPlayer";
    private static final int INK = 0xfffafafa, MUTED = 0xffafb2be, BLUE = 0xffa3caff;
    private final Context context;
    private final WindowManager windows;
    private final Handler handler = new Handler(Looper.getMainLooper());
    private LinearLayout surface;
    private TextView title, artist, toggle, clock;
    private SeekBar progress;
    private boolean expanded, dragging, playing;
    private String song, credit;
    private long base, updated, duration;

    PlayerPill(Context context) {
        this.context = context;
        windows = context.getSystemService(WindowManager.class);
    }

    private static SharedPreferences prefs(Context c) {
        return c.getSharedPreferences("media", Context.MODE_PRIVATE);
    }

    static void configure(Activity a) {
        boolean enabled = prefs(a).getBoolean(ENABLED, false) && Settings.canDrawOverlays(a);
        new AlertDialog.Builder(a).setTitle(R.string.player_pill)
            .setMessage(enabled ? "Hide the floating player? Lock-screen controls will stay available."
                : "Show a small music player over other apps while Sonora plays? Android will ask you to allow display over other apps. Use this shortcut again to turn it off.")
            .setNegativeButton(android.R.string.cancel, null)
            .setPositiveButton(enabled ? "Turn off" : "Enable", (dialog, which) -> {
                prefs(a).edit().putBoolean(ENABLED, !enabled).apply();
                if (!enabled && !Settings.canDrawOverlays(a)) {
                    try {
                        a.startActivity(new Intent(Settings.ACTION_MANAGE_OVERLAY_PERMISSION,
                            Uri.parse("package:" + a.getPackageName())));
                    } catch (ActivityNotFoundException error) {
                        Toast.makeText(a, "Allow display over other apps in Sonora's app settings", Toast.LENGTH_LONG).show();
                    }
                }
            }).show();
    }

    private int dp(int value) { return Math.round(value * context.getResources().getDisplayMetrics().density); }
    private LinearLayout row() {
        LinearLayout row = new LinearLayout(context);
        row.setGravity(Gravity.CENTER_VERTICAL);
        return row;
    }
    private TextView text(String label, int size, int color) {
        TextView v = new TextView(context);
        v.setText(label);
        v.setTextColor(color);
        v.setTextSize(size);
        v.setSingleLine();
        v.setEllipsize(TextUtils.TruncateAt.END);
        return v;
    }
    private TextView action(String label, String description, Runnable click) {
        TextView v = text(label, 15, INK);
        v.setGravity(Gravity.CENTER);
        v.setMinHeight(dp(44));
        v.setMinWidth(dp(44));
        v.setContentDescription(description);
        v.setOnClickListener(x -> click.run());
        return v;
    }

    void show() {
        if (surface != null || song == null || !prefs(context).getBoolean(ENABLED, false)
                || !Settings.canDrawOverlays(context)) return;
        surface = row();
        surface.setOrientation(LinearLayout.VERTICAL);
        surface.setElevation(dp(6));
        surface.setOnTouchListener((v, event) -> {
            if (expanded && event.getActionMasked() == MotionEvent.ACTION_OUTSIDE) build(false);
            return false;
        });
        build(false);
        try {
            windows.addView(surface, params());
        } catch (SecurityException | WindowManager.BadTokenException denied) {
            surface = null;
        }
    }

    private WindowManager.LayoutParams params() {
        int width = expanded ? Math.min(dp(356), context.getResources().getDisplayMetrics().widthPixels - dp(24))
                             : WindowManager.LayoutParams.WRAP_CONTENT;
        WindowManager.LayoutParams p = new WindowManager.LayoutParams(width,
            WindowManager.LayoutParams.WRAP_CONTENT, WindowManager.LayoutParams.TYPE_APPLICATION_OVERLAY,
            WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE | WindowManager.LayoutParams.FLAG_NOT_TOUCH_MODAL
                | WindowManager.LayoutParams.FLAG_WATCH_OUTSIDE_TOUCH, PixelFormat.TRANSLUCENT);
        p.gravity = Gravity.TOP | Gravity.CENTER_HORIZONTAL;
        p.y = dp(5);
        p.setTitle("Sonora player");
        return p;
    }

    private void build(boolean full) {
        expanded = full;
        dragging = false;
        handler.removeCallbacksAndMessages(null);
        surface.removeAllViews();
        GradientDrawable background = new GradientDrawable();
        background.setColor(0xff101114);
        background.setCornerRadius(dp(full ? 25 : 20));
        surface.setBackground(background);
        surface.setPadding(dp(15), dp(full ? 10 : 0), dp(15), dp(full ? 6 : 0));
        surface.setOnClickListener(full ? null : v -> build(true));
        if (!full) {
            title = text("", 13, INK);
            title.setMaxWidth(dp(205));
            title.setMinHeight(dp(36));
            title.setGravity(Gravity.CENTER);
            surface.addView(title);
        } else {
            LinearLayout heading = row(), details = row();
            details.setOrientation(LinearLayout.VERTICAL);
            title = text(song, 17, INK);
            title.setTypeface(Typeface.DEFAULT_BOLD);
            details.addView(title);
            artist = text(credit, 13, MUTED);
            details.addView(artist);
            heading.addView(details, new LinearLayout.LayoutParams(0, -2, 1));
            heading.addView(action("⌃", "Collapse", () -> build(false)));
            surface.addView(heading);
            progress = new SeekBar(context);
            progress.setMax(10000);
            progress.setProgressTintList(android.content.res.ColorStateList.valueOf(BLUE));
            progress.setThumbTintList(android.content.res.ColorStateList.valueOf(BLUE));
            progress.setOnSeekBarChangeListener(new SeekBar.OnSeekBarChangeListener() {
                public void onStartTrackingTouch(SeekBar v) { dragging = true; }
                public void onProgressChanged(SeekBar v, int value, boolean user) {
                    if (user) clock.setText(time(duration * value / 10000) + " / " + time(duration));
                }
                public void onStopTrackingTouch(SeekBar v) {
                    dragging = false;
                    base = duration * v.getProgress() / 10000;
                    updated = SystemClock.elapsedRealtime();
                    PlaybackService.command(5, base);
                }
            });
            surface.addView(progress, -1, dp(40));
            clock = text("", 12, MUTED);
            clock.setGravity(Gravity.CENTER);
            surface.addView(clock);
            LinearLayout controls = row();
            controls.addView(action("Playlists", "Choose playlist", () -> PlaybackService.command(6, 0)),
                new LinearLayout.LayoutParams(0, -2, 1));
            controls.addView(action("◀◀", "Previous", () -> PlaybackService.command(4, 0)));
            toggle = action("", "Play", () -> PlaybackService.command(playing ? 2 : 1, 0));
            controls.addView(toggle);
            controls.addView(action("▶▶", "Next", () -> PlaybackService.command(3, 0)));
            surface.addView(controls);
        }
        if (surface.isAttachedToWindow()) windows.updateViewLayout(surface, params());
        refresh();
    }

    void playlists(String names) {
        if (surface == null || !expanded) return;
        handler.removeCallbacksAndMessages(null);
        surface.removeAllViews();
        surface.addView(action("‹   Playlists", "Back to player", () -> build(true)));
        ScrollView scroll = new ScrollView(context);
        LinearLayout list = row();
        list.setOrientation(LinearLayout.VERTICAL);
        list.addView(action("All songs", "All songs", () -> select(8, 0)), -1, -2);
        if (!names.isEmpty()) {
            String[] labels = names.split("\n");
            for (int i = 0; i < labels.length; i++) {
                final int index = i;
                list.addView(action(labels[i], labels[i], () -> select(7, index)), -1, -2);
            }
        } else list.addView(text("No saved playlists", 14, MUTED));
        scroll.addView(list);
        surface.addView(scroll, -1, Math.min(dp(210), context.getResources().getDisplayMetrics().heightPixels / 3));
    }
    private void select(int code, int index) {
        PlaybackService.command(code, index);
        build(true);
    }
    void update(String name, String artistName, boolean active, long position, long total) {
        song = name;
        credit = artistName;
        playing = active;
        base = position;
        duration = total;
        updated = SystemClock.elapsedRealtime();
        if (surface != null && title.isAttachedToWindow()) refresh();
    }
    private static String time(long ms) {
        return String.format(Locale.ROOT, "%d:%02d", ms / 60000, ms / 1000 % 60);
    }
    private void refresh() {
        title.setText(expanded ? song : (playing ? "♫   " : "Ⅱ   ") + song);
        if (!expanded) return;
        artist.setText(credit);
        toggle.setText(playing ? "Ⅱ" : "▶");
        toggle.setContentDescription(playing ? "Pause" : "Play");
        progress.setEnabled(duration > 0);
        handler.removeCallbacksAndMessages(null);
        tick();
    }
    private void tick() {
        if (!dragging) {
            long pos = Math.min(duration, base + (playing ? SystemClock.elapsedRealtime() - updated : 0));
            progress.setProgress(duration > 0 ? (int)(pos * 10000 / duration) : 0);
            clock.setText(duration > 0 ? time(pos) + " / " + time(duration) : "Live");
        }
        if (playing) handler.postDelayed(this::tick, 500);
    }
    void hide() {
        handler.removeCallbacksAndMessages(null);
        if (surface != null) windows.removeView(surface);
        surface = null;
    }
}
