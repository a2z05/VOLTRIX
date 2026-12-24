package com.vnerxy.voltrix;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.DialogInterface;
import android.os.Bundle;
import android.os.Handler;
import android.text.InputType;
import android.view.Gravity;
import android.view.View;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;
import org.json.JSONObject;

public final class MainActivity extends Activity {
    private static final String[] MODES = {"fast", "normal", "slow"};
    private final TextView[] modes = new TextView[3];
    private final Handler tick = new Handler();
    private Ui.Dots level;
    private TextView live, thermal, hot, limit, night, target, by, popup;
    private JSONObject s = new JSONObject();
    private LinearLayout root;

    private final Ui.Done show = new Ui.Done() {
        public void done(JSONObject j) { if (j == null) live.setText("Module not reachable. Grant root and reboot."); else render(j); }
    };
    private final Runnable poll = new Runnable() {
        public void run() { Ui.core("status", show); tick.postDelayed(this, 2000); }
    };

    @Override protected void onCreate(Bundle b) {
        super.onCreate(b);
        root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        int m = Ui.dp(this, 20);
        root.setPadding(m, m * 2, m, m * 2);
        add(new Ui.Dots(this, "VOLTRIX", 3.5f), 0);
        level = new Ui.Dots(this, "--%", 11);
        add(level, 36);
        live = Ui.text(this, "Reading battery", 14, Ui.GREY);
        add(live, 14);

        heading("Speed (tap the selected one to set any wattage)");
        for (int i = 0; i < 3; i++) {
            final String mode = MODES[i];
            modes[i] = Ui.pill(this, mode, new View.OnClickListener() {
                public void onClick(View v) {
                    if (mode.equals(s.optString("mode"))) ask(mode + " charging, watts (5 to 240)", mode + "_w", false);
                    else send("mode", mode);
                }
            });
        }
        add(Ui.row(this, modes), 0);

        heading("Battery care");
        limit = item("limit", "Stop at percent (0 turns it off)", false);
        thermal = toggle("thermal");
        hot = item("hot", "Restore protection at °C (35 to 48)", false);

        heading("Night charging");
        night = toggle("night");
        target = item("night_target", "Charge to percent", false);
        by = item("night_by", "Ready by, 24-hour HHMM", true);

        heading("Popup");
        popup = toggle("popup");

        ScrollView sv = new ScrollView(this);
        sv.setBackgroundColor(Ui.BLACK);
        sv.addView(root);
        setContentView(sv);
    }

    private void add(View v, int top) {
        LinearLayout.LayoutParams p = new LinearLayout.LayoutParams(v instanceof Ui.Dots ? -2 : -1, -2);
        p.topMargin = Ui.dp(this, top);
        root.addView(v, p);
    }

    private void heading(String t) {
        TextView h = Ui.text(this, t, 12, Ui.GREY);
        h.setPadding(0, 0, 0, Ui.dp(this, 2));
        add(h, 32);
    }

    private TextView item(final String key, final String prompt, final boolean digits) {
        TextView t = Ui.pill(this, key, new View.OnClickListener() {
            public void onClick(View v) { ask(prompt, key, digits); }
        });
        add(t, 8);
        return t;
    }

    private TextView toggle(final String key) {
        TextView t = Ui.pill(this, key, new View.OnClickListener() {
            public void onClick(View v) { send(key, "1".equals(s.optString(key)) ? "0" : "1"); }
        });
        add(t, 8);
        return t;
    }

    private void ask(String title, final String key, boolean digits) {
        final EditText e = new EditText(this);
        e.setInputType(InputType.TYPE_CLASS_NUMBER);
        e.setText(s.optString(key));
        e.setGravity(Gravity.CENTER);
        e.selectAll();
        new AlertDialog.Builder(this, android.R.style.Theme_DeviceDefault_Dialog_Alert)
            .setTitle(title).setView(e).setNegativeButton("Cancel", null)
            .setPositiveButton("Save", new DialogInterface.OnClickListener() {
                public void onClick(DialogInterface d, int w) {
                    String v = e.getText().toString();
                    if (v.matches("[0-9]{1,4}")) send(key, v);
                }
            }).show();
    }

    /** Shows the choice at once, then confirms it with what the core reports. */
    private void send(String key, String value) {
        try { s.put(key, value); render(s); } catch (Exception ignored) { }
        Ui.core("set " + key + " " + value, new Ui.Done() {
            public void done(JSONObject j) { if (j == null) Ui.failed(MainActivity.this); else render(j); }
        });
    }

    private void render(JSONObject j) {
        s = j;
        level.set(j.optInt("cap") + "%");
        String state = !j.optBoolean("online") ? "On battery"
                : j.optBoolean("paused") ? "Paused at limit" : "Charging";
        String note = "step".equals(j.optString("method")) ? "\nThis kernel ignores the watt value, using speed steps" : "";
        live.setText(state + "\n" + j.optDouble("watts") + " W now, " + j.optDouble("temp") + " °C" + note);
        for (int i = 0; i < 3; i++) {
            modes[i].setText(MODES[i] + "\n" + j.optString(MODES[i] + "_w") + " W");
            Ui.select(modes[i], MODES[i].equals(j.optString("mode")));
        }
        limit.setText("Charge limit: " + ("0".equals(j.optString("limit")) ? "off" : j.optString("limit") + "%"));
        flag(thermal, "Lift thermal throttle in fast mode", j, "thermal");
        hot.setText("Restore protection at " + j.optString("hot") + " °C");
        flag(night, "Slow charge overnight", j, "night");
        target.setText("Charge to " + j.optString("night_target") + "%");
        by.setText("Ready by " + j.optString("night_by"));
        flag(popup, "Show card on plug-in", j, "popup");
    }

    private void flag(TextView t, String label, JSONObject j, String key) {
        boolean on = "1".equals(j.optString(key));
        t.setText(label + ": " + (on ? "on" : "off"));
        Ui.select(t, on);
    }

    @Override protected void onResume() { super.onResume(); poll.run(); }
    @Override protected void onPause() { super.onPause(); tick.removeCallbacks(poll); }
}
