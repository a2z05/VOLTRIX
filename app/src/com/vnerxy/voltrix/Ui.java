package com.vnerxy.voltrix;

import android.content.Context;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.graphics.Typeface;
import android.graphics.drawable.GradientDrawable;
import android.os.Handler;
import android.os.Looper;
import android.view.Gravity;
import android.view.View;
import android.widget.LinearLayout;
import android.widget.TextView;
import android.widget.Toast;
import java.io.BufferedReader;
import java.io.InputStreamReader;
import java.util.concurrent.Executor;
import java.util.concurrent.Executors;
import org.json.JSONObject;

/** Black and white widgets, plus the bridge to the Rust core. */
final class Ui {
    static final int BLACK = 0xFF000000, WHITE = 0xFFFFFFFF, GREY = 0xFF8A8A8A, LINE = 0xFF2E2E2E;
    private static final Executor IO = Executors.newSingleThreadExecutor();
    private static final Handler MAIN = new Handler(Looper.getMainLooper());

    interface Done { void done(JSONObject state); }

    private static Process shell;
    private static BufferedReader reply;

    /** Runs the core through one reused root shell. state is null on failure. */
    static void core(final String args, final Done cb) {
        IO.execute(new Runnable() {
            public void run() {
                JSONObject j = null;
                try {
                    if (shell == null) {
                        shell = new ProcessBuilder("su").start();
                        reply = new BufferedReader(new InputStreamReader(shell.getInputStream()));
                    }
                    String cmd = "/data/adb/modules/voltrix/bin/voltrix " + args + " 2>/dev/null || echo ERR\n";
                    shell.getOutputStream().write(cmd.getBytes("UTF-8"));
                    shell.getOutputStream().flush();
                    String line = reply.readLine();
                    if (line == null) drop(); else if (line.startsWith("{")) j = new JSONObject(line);
                } catch (Exception e) { drop(); }
                final JSONObject out = j;
                MAIN.post(new Runnable() { public void run() { cb.done(out); } });
            }
        });
    }

    private static void drop() {
        if (shell != null) shell.destroy();
        shell = null;
    }

    /** Ends the root shell once nothing is on screen. */
    static void close() {
        IO.execute(new Runnable() { public void run() { drop(); } });
    }

    static String clock(String hhmm) {
        return hhmm.length() == 4 ? hhmm.substring(0, 2) + ":" + hhmm.substring(2) : hhmm;
    }

    static int dp(Context c, float v) {
        return (int) (v * c.getResources().getDisplayMetrics().density + 0.5f);
    }

    static GradientDrawable box(Context c, int fill, int stroke, float radius) {
        GradientDrawable g = new GradientDrawable();
        g.setColor(fill);
        g.setStroke(dp(c, 1), stroke);
        g.setCornerRadius(dp(c, radius));
        return g;
    }

    static TextView text(Context c, String s, float sp, int color) {
        TextView t = new TextView(c);
        t.setText(s);
        t.setTextSize(sp);
        t.setTextColor(color);
        t.setTypeface(Typeface.MONOSPACE);
        return t;
    }

    static TextView pill(Context c, String s, View.OnClickListener l) {
        TextView t = text(c, s, 13, WHITE);
        t.setGravity(Gravity.CENTER);
        t.setMinHeight(dp(c, 48));
        t.setPadding(dp(c, 12), dp(c, 8), dp(c, 12), dp(c, 8));
        t.setOnClickListener(l);
        select(t, false);
        return t;
    }

    static void select(TextView t, boolean on) {
        t.setTextColor(on ? BLACK : WHITE);
        t.setBackground(box(t.getContext(), on ? WHITE : BLACK, on ? WHITE : LINE, 40));
    }

    static LinearLayout row(Context c, View... kids) {
        LinearLayout r = new LinearLayout(c);
        for (int i = 0; i < kids.length; i++) {
            LinearLayout.LayoutParams p = new LinearLayout.LayoutParams(0, -2, 1);
            if (i > 0) p.leftMargin = dp(c, 8);
            r.addView(kids[i], p);
        }
        return r;
    }

    static void failed(Context c) {
        Toast.makeText(c, "No answer from the module. Grant root to VOLTRIX in your root manager, and check the module is on.", Toast.LENGTH_LONG).show();
    }

    /** 5x7 dot-matrix lettering. */
    static final class Dots extends View {
        private static final String KEYS = "0123456789%VOLTRIX-";
        private static final String[] G = {
            "0E11131519110E", "040C040404040E", "0E11010204081F", "1F02040201110E", "02060A121F0202",
            "1F101E0101110E", "0608101E11110E", "1F010204080808", "0E11110E11110E", "0E11110F01020C",
            "18190204081303", "11111111110A04", "0E11111111110E", "1010101010101F", "1F040404040404",
            "1E11111E141211", "0E04040404040E", "11110A040A1111", "0000000E000000"};
        private final Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);
        private final float pitch;
        private String s;

        Dots(Context c, String s, float pitchDp) {
            super(c);
            this.s = s;
            pitch = dp(c, 1) * pitchDp;
        }

        void set(String v) { if (v.equals(s)) return; s = v; requestLayout(); invalidate(); }

        @Override protected void onMeasure(int w, int h) {
            setMeasuredDimension((int) (pitch * Math.max(1, s.length() * 6 - 1)), (int) (pitch * 7));
        }

        @Override protected void onDraw(Canvas canvas) {
            paint.setColor(WHITE);
            for (int i = 0; i < s.length(); i++) {
                int k = KEYS.indexOf(s.charAt(i));
                if (k < 0) continue;
                for (int y = 0; y < 7; y++) {
                    int bits = Integer.parseInt(G[k].substring(y * 2, y * 2 + 2), 16);
                    for (int x = 0; x < 5; x++)
                        if ((bits & (16 >> x)) != 0)
                            canvas.drawCircle(pitch * (i * 6 + x + 0.5f), pitch * (y + 0.5f), pitch * 0.4f, paint);
                }
            }
        }
    }
}
