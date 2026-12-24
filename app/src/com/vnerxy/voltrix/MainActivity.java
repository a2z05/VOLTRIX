package com.vnerxy.voltrix;

import android.app.Activity;
import android.app.AlertDialog;
import android.app.TimePickerDialog;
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
import android.widget.TimePicker;
import java.util.Locale;
import org.json.JSONObject;

public final class MainActivity extends Activity {
    private static final String[] MODES = {"fast", "normal", "slow"};
    private final TextView[] modes = new TextView[3];
    private final Handler tick = new Handler();
    private Ui.Dots level;
    private TextView live, thermal, hot, limit, night, target, by, popup, secs, place, grant, from, auto;
    private JSONObject s = new JSONObject();
    private boolean visible;
    private LinearLayout root;

    private final Ui.Done show = new Ui.Done() {
        public void done(JSONObject j) { tick.removeCallbacks(poll);
            if (j == null) {
                // Stop polling so a denied request is not repeated every two seconds.
                live.setText("Root access needed.\nAllow it in the prompt. KernelSU and APatch show none: enable VOLTRIX in the manager, then tap below.");
                grant.setVisibility(View.VISIBLE);
            } else {
                grant.setVisibility(View.GONE);
                render(j);
                if (visible) tick.postDelayed(poll, 2000);
            }
        }
    };
    private final Runnable poll = new Runnable() {
        public void run() { Ui.core("status", show); }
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
        grant = Ui.pill(this, "Ask for root again", new View.OnClickListener() {
            public void onClick(View v) { poll.run(); }
        });
        add(grant, 12);
        grant.setVisibility(View.GONE);

        heading("Speed (tap the selected one to set any wattage)");
        for (int i = 0; i < 3; i++) {
            final String mode = MODES[i];
            modes[i] = Ui.pill(this, mode, new View.OnClickListener() {
                public void onClick(View v) {
                    if (mode.equals(s.optString("mode")) && !s.optBoolean("night_active")) ask(mode + " charging, watts (5 to 240)", mode + "_w", false);
                    else send("mode", mode + " session off");
                }
            });
        }
        add(Ui.row(this, modes), 0);

        heading("Battery care");
        limit = item("limit", "Stop at percent (0 turns it off)", false);
        thermal = toggle("thermal");
        hot = item("hot", "Restore protection at °C (35 to 48)", false);

        heading("Overnight charging");
        night = toggle("night");
        from = time("night_from");
        by = time("night_by");
        target = item("night_target", "Charge to percent (20 to 100)", false);
        auto = toggle("night_auto");

        heading("Popup");
        popup = toggle("popup");
        secs = item("card_secs", "Seconds on screen (3 to 60)", false);
        place = toggle("card_top");

        heading("Reset");
        add(Ui.pill(this, "Restore default settings", new View.OnClickListener() {
            public void onClick(View v) {
                new AlertDialog.Builder(MainActivity.this, android.R.style.Theme_DeviceDefault_Dialog_Alert)
                    .setTitle("Restore default settings?").setNegativeButton("Cancel", null)
                    .setPositiveButton("Restore", new DialogInterface.OnClickListener() {
                        public void onClick(DialogInterface d, int w) { Ui.core("defaults", show); }
                    }).show();
            }
        }), 8);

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

    private TextView time(final String key) {
        TextView t = Ui.pill(this, key, new View.OnClickListener() {
            public void onClick(View v) {
                String now = s.optString(key, "0000");
                if (!now.matches("[0-9]{4}")) return;
                new TimePickerDialog(MainActivity.this, android.R.style.Theme_DeviceDefault_Dialog_Alert,
                    new TimePickerDialog.OnTimeSetListener() {
                        public void onTimeSet(TimePicker p, int h, int m) {
                            send(key, String.format(Locale.US, "%02d%02d", h, m));
                        }
                    }, Integer.parseInt(now.substring(0, 2)), Integer.parseInt(now.substring(2)), true).show();
            }
        });
        add(t, 8);
        return t;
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
            Ui.select(modes[i], !j.optBoolean("night_active") && MODES[i].equals(j.optString("mode")));
        }
        limit.setText("Charge limit: " + ("0".equals(j.optString("limit")) ? "off" : j.optString("limit") + "%"));
        flag(thermal, "Lift thermal throttle in fast mode", j, "thermal");
        hot.setText("Restore protection at " + j.optString("hot") + " °C");
        flag(night, "Overnight option on the card", j, "night");
        from.setText("Night starts " + Ui.clock(j.optString("night_from")));
        by.setText("Ready by " + Ui.clock(j.optString("night_by")));
        target.setText("Charge to " + j.optString("night_target") + "%");
        flag(auto, "Start by itself every night", j, "night_auto");
        if (j.optBoolean("night_active")) live.append("\nOvernight charging is on");
        flag(popup, "Show card on plug-in", j, "popup");
        secs.setText("Card stays " + j.optString("card_secs") + " s");
        flag(place, "Card at top of screen", j, "card_top");
    }

    private void flag(TextView t, String label, JSONObject j, String key) {
        boolean on = "1".equals(j.optString(key));
        t.setText(label + ": " + (on ? "on" : "off"));
        Ui.select(t, on);
    }

    @Override protected void onResume() { super.onResume(); visible = true; poll.run(); }
    @Override protected void onPause() { super.onPause(); visible = false; tick.removeCallbacks(poll); Ui.close(); }
}
