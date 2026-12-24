package com.vnerxy.voltrix;

import android.app.Service;
import android.content.Intent;
import android.graphics.PixelFormat;
import android.os.Handler;
import android.os.IBinder;
import android.view.Gravity;
import android.view.View;
import android.view.WindowManager;
import android.widget.LinearLayout;
import android.widget.TextView;
import org.json.JSONObject;

/** Small bottom card shown on plug-in. The rest of the screen stays usable. */
public final class Card extends Service {
    private static final String[] MODES = {"fast", "normal", "slow"};
    private final TextView[] modes = new TextView[3];
    private final Handler timer = new Handler();
    private LinearLayout card;
    private TextView night;
    private boolean nightOn;
    private int seconds = 8;
    private Ui.Dots level;
    private final Runnable close = new Runnable() { public void run() { stopSelf(); } };
    private final Ui.Done show = new Ui.Done() {
        public void done(JSONObject j) {
            if (card == null) return;
            if (j == null) { Ui.failed(Card.this); return; }
            level.set(j.optInt("cap") + "%");
            seconds = j.optInt("card_secs", 8);
            WindowManager.LayoutParams lp = (WindowManager.LayoutParams) card.getLayoutParams();
            lp.gravity = (j.optInt("card_top") == 1 ? Gravity.TOP : Gravity.BOTTOM) | Gravity.CENTER_HORIZONTAL;
            ((WindowManager) getSystemService(WINDOW_SERVICE)).updateViewLayout(card, lp);
            restartTimer();
            for (int i = 0; i < 3; i++) {
                modes[i].setText(MODES[i] + "\n" + j.optString(MODES[i] + "_w") + " W");
                Ui.select(modes[i], !j.optBoolean("night_active") && MODES[i].equals(j.optString("mode")));
            }
            nightOn = j.optBoolean("night_active");
            night.setVisibility(j.optBoolean("night_now") ? View.VISIBLE : View.GONE);
            night.setText(nightOn
                    ? "Overnight on: " + j.optString("night_target") + "% by " + Ui.clock(j.optString("night_by"))
                    : "Overnight off, tap to start");
            Ui.select(night, nightOn);
        }
    };

    @Override public IBinder onBind(Intent i) { return null; }

    @Override public int onStartCommand(Intent i, int flags, int id) {
        if (card == null) build();
        Ui.core("status", show);
        restartTimer();
        return START_NOT_STICKY;
    }

    private void restartTimer() {
        timer.removeCallbacks(close);
        timer.postDelayed(close, seconds * 1000L);
    }

    private void build() {
        card = new LinearLayout(this);
        card.setOrientation(LinearLayout.VERTICAL);
        int m = Ui.dp(this, 16);
        card.setPadding(m, m, m, m);
        card.setBackground(Ui.box(this, Ui.BLACK, Ui.LINE, 28));
        level = new Ui.Dots(this, "--%", 4);
        TextView x = Ui.text(this, "Close", 13, Ui.GREY);
        x.setPadding(m, Ui.dp(this, 6), 0, Ui.dp(this, 6));
        x.setOnClickListener(new View.OnClickListener() { public void onClick(View v) { stopSelf(); } });
        LinearLayout top = new LinearLayout(this);
        top.setGravity(Gravity.CENTER_VERTICAL);
        top.addView(level);
        top.addView(new View(this), new LinearLayout.LayoutParams(0, 1, 1));
        top.addView(x);
        card.addView(top);
        for (int i = 0; i < 3; i++) {
            final String mode = MODES[i];
            modes[i] = Ui.pill(this, mode, new View.OnClickListener() {
                public void onClick(View v) {
                    for (int k = 0; k < 3; k++) Ui.select(modes[k], MODES[k].equals(mode));
                    Ui.core("set mode " + mode + " session off", show);
                    restartTimer();
                }
            });
        }
        LinearLayout row = Ui.row(this, modes);
        row.setPadding(0, m, 0, 0);
        card.addView(row);

        night = Ui.pill(this, "Overnight", new View.OnClickListener() {
            public void onClick(View v) {
                Ui.core("set session " + (nightOn ? "off" : "on"), show);
                restartTimer();
            }
        });
        night.setVisibility(View.GONE);
        LinearLayout.LayoutParams np = new LinearLayout.LayoutParams(-1, -2);
        np.topMargin = Ui.dp(this, 8);
        card.addView(night, np);

        int width = getResources().getDisplayMetrics().widthPixels - Ui.dp(this, 24);
        WindowManager.LayoutParams p = new WindowManager.LayoutParams(
                Math.min(width, Ui.dp(this, 420)), WindowManager.LayoutParams.WRAP_CONTENT,
                2038, // TYPE_APPLICATION_OVERLAY
                WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE | WindowManager.LayoutParams.FLAG_NOT_TOUCH_MODAL,
                PixelFormat.TRANSLUCENT);
        p.gravity = Gravity.BOTTOM | Gravity.CENTER_HORIZONTAL;
        p.y = Ui.dp(this, 32);
        try { ((WindowManager) getSystemService(WINDOW_SERVICE)).addView(card, p); }
        catch (RuntimeException e) { card = null; stopSelf(); }
    }

    @Override public void onDestroy() {
        timer.removeCallbacks(close);
        if (card != null) ((WindowManager) getSystemService(WINDOW_SERVICE)).removeView(card);
        card = null;
        Ui.close();
    }
}
