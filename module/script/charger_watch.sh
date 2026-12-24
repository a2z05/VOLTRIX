#!/system/bin/sh
# =================================================================
#  VOLTRIX — Charger Connect Watcher v1.0
#  Adaptive-interval, change-detection design. Uses MODDIR (a
#  known-stable path resolved once at startup) for self-relaunch
#  rather than $0.
#
#  Author: a2z
# =================================================================

CFGDIR=/data/adb/voltrix
CONFIG=$CFGDIR/config.sh
LOG=$CFGDIR/watcher.log
MODDIR=$(dirname "$0")
APPLY_SCRIPT="$MODDIR/charge.sh"

BATT=/sys/class/power_supply/battery

log() { echo "[$(date '+%T')] $*" >> "$LOG"; }

PKG=com.vnerxy.voltrix
# Surface the VOLTRIX card when the charger state changes. Root reaches the
# app's exported ShowCardReceiver; the app posts the notification itself, so
# a denied notification permission just means no card (silent, no error).
notify_card() {
    # Re-assert the overlay appop right before the card draws — root grant
    # replaces the manual "display over other apps" toggle entirely.
    /system/bin/appops set "$PKG" SYSTEM_ALERT_WINDOW allow >/dev/null 2>&1 || true
    # A force-stopped app silently drops broadcasts — clear stopped state first.
    /system/bin/cmd package set-stopped-state "$PKG" false >/dev/null 2>&1 || true
    if [ "$1" = "cancel" ]; then
        /system/bin/am broadcast -n "$PKG/.ShowCardReceiver" -a "$PKG.SHOW_CARD" --ez cancel true >/dev/null 2>&1
    else
        /system/bin/am broadcast -n "$PKG/.ShowCardReceiver" -a "$PKG.SHOW_CARD" --ez fast "$1" >/dev/null 2>&1
    fi
}

get_status() {
    [ -r "$BATT/status" ] && cat "$BATT/status" 2>/dev/null || echo "Unknown"
}

# Cable in or out — from the supply's online flag, not battery status. While
# the module holds input_suspend the battery says "Not charging" with the
# cable still plugged in, and a status-based watcher reads that as an
# unplug: it strips fast_consent, cancels the card and re-applies, then the
# next apply suspends again — a churn that looks like "it does nothing".
get_online() {
    local v n
    for n in /sys/class/power_supply/usb*/online /sys/class/power_supply/DC*/online; do
        v=$(cat "$n" 2>/dev/null)
        [ -n "$v" ] && break
    done
    if [ -z "$v" ]; then
        case "$(get_status)" in
            Charging|Full) echo 1 ;;
            *) echo 0 ;;
        esac
    else
        echo "$v" | tr -cd '01' | head -c1
    fi
}

get_temp_raw() {
    [ -r "$BATT/temp" ] && cat "$BATT/temp" 2>/dev/null || echo ""
}

get_cap() {
    [ -r "$BATT/capacity" ] && cat "$BATT/capacity" 2>/dev/null || echo 0
}

CHARGING_POLL_SECONDS=15
TEMP_CHANGE_THRESHOLD_TENTHS=5
IDLE_POLL_SECONDS=5
AUTO_TRIGGER_ENABLED=true
[ -f "$CONFIG" ] && . "$CONFIG"
[ -n "$AUTO_TRIGGER_POLL_SECONDS" ] && CHARGING_POLL_SECONDS=$AUTO_TRIGGER_POLL_SECONDS
[ -n "$AUTO_TRIGGER_IDLE_POLL_SECONDS" ] && IDLE_POLL_SECONDS=$AUTO_TRIGGER_IDLE_POLL_SECONDS

if [ "$AUTO_TRIGGER_ENABLED" != "true" ]; then
    log "Auto-trigger disabled in config, watcher exiting immediately"
    exit 0
fi

log "Charger watcher starting (adaptive: ${CHARGING_POLL_SECONDS}s charging / ${IDLE_POLL_SECONDS}s idle)"

last_status=$(get_status)
last_online=$(get_online)
last_temp_raw=$(get_temp_raw)
last_full_apply_ts=0
night_target_hit=0
night_suspended=0
slow_final_applied=0
checks=0
MAX_CHECKS=4000

while [ "$checks" -lt "$MAX_CHECKS" ]; do
    if [ "$last_online" = "1" ]; then
        sleep "$CHARGING_POLL_SECONDS"
    else
        sleep "$IDLE_POLL_SECONDS"
    fi

    AUTO_TRIGGER_ENABLED=true
    CHARGING_POLL_SECONDS=15
    IDLE_POLL_SECONDS=5
    [ -f "$CONFIG" ] && . "$CONFIG"
    [ -n "$AUTO_TRIGGER_POLL_SECONDS" ] && CHARGING_POLL_SECONDS=$AUTO_TRIGGER_POLL_SECONDS
    [ -n "$AUTO_TRIGGER_IDLE_POLL_SECONDS" ] && IDLE_POLL_SECONDS=$AUTO_TRIGGER_IDLE_POLL_SECONDS

    if [ "$AUTO_TRIGGER_ENABLED" != "true" ]; then
        log "Auto-trigger disabled mid-run, watcher exiting"
        exit 0
    fi

    current_status=$(get_status)
    current_online=$(get_online)
    now_ts=$(date +%s)

    # Edges follow the CABLE (online), not the battery's word: a port we
    # suspended ourselves reports "Not charging" with the cable still in, and
    # treating that as an unplug used to strip fast_consent and re-apply
    # every single poll.
    if [ "$current_online" = "1" ]; then
        if [ "$last_online" != "1" ]; then
            log "Charger connected (status $last_status) — full apply"
            sh "$APPLY_SCRIPT" >> "$LOG" 2>&1
            last_full_apply_ts=$now_ts
            if [ "$(cat /data/adb/voltrix/thermal_gate_state 2>/dev/null)" = "1" ]; then
                notify_card true
            else
                notify_card false
            fi
        else
            current_temp_raw=$(get_temp_raw)
            temp_changed=0
            if [ -n "$current_temp_raw" ] && [ -n "$last_temp_raw" ]; then
                diff=$((current_temp_raw - last_temp_raw))
                [ "$diff" -lt 0 ] && diff=$((0 - diff))
                [ "$diff" -ge "$TEMP_CHANGE_THRESHOLD_TENTHS" ] && temp_changed=1
            fi
            time_since_last=$((now_ts - last_full_apply_ts))
            recheck_after=600
            slow_final_hit=0
            ncap=$(get_cap)
            if [ "$NIGHT_ENABLED" = "true" ] 2>/dev/null; then
                # Scheduled night charging needs a quick phase/target recheck.
                recheck_after=300
                if [ "$ncap" -lt "$NIGHT_TARGET" ] 2>/dev/null; then
                    night_suspended=0
                elif [ "$night_suspended" = "0" ]; then
                    night_target_hit=1
                fi
            fi
            if [ -f "$CFGDIR/slow_charge_until" ]; then
                # The one-shot slow session also needs to switch to the
                # selected profile during its final hour.
                recheck_after=300
                slow_deadline=$(cat "$CFGDIR/slow_charge_until" 2>/dev/null)
                slow_now=$(date +%s)
                case "$slow_deadline" in ''|*[!0-9]*) slow_deadline=0 ;; esac
                slow_left=$((slow_deadline - slow_now))
                if [ "$slow_deadline" -le "$slow_now" ] 2>/dev/null; then
                    rm -f "$CFGDIR/slow_charge_until"
                    slow_final_applied=0
                elif [ "$slow_left" -le 3600 ] && [ "$slow_final_applied" = "0" ]; then
                    slow_final_hit=1
                fi
            fi
            if [ "$temp_changed" = "1" ] || [ "$night_target_hit" = "1" ] || [ "$slow_final_hit" = "1" ] || [ "$time_since_last" -ge "$recheck_after" ]; then
                log "Re-check (temp=$temp_changed night_hit=${night_target_hit} slow_final=${slow_final_hit}, ${time_since_last}s since last) — full apply"
                sh "$APPLY_SCRIPT" >> "$LOG" 2>&1
                last_full_apply_ts=$now_ts
                last_temp_raw=$current_temp_raw
                night_target_hit=0
                [ "$slow_final_hit" = "1" ] && slow_final_applied=1
                [ "${ncap:-0}" -ge "${NIGHT_TARGET:-999}" ] 2>/dev/null && night_suspended=1
            fi
        fi
    else
        if [ "$last_online" = "1" ]; then
            log "Charger disconnected — restoring thermal protection"
            rm -f /data/adb/voltrix/fast_consent /data/adb/voltrix/slow_charge_until /data/adb/voltrix/normal_charge_session
            sh "$APPLY_SCRIPT" >> "$LOG" 2>&1
            notify_card cancel
        fi
    fi

    # Refresh state.json — every charging cycle, idle only every 12th check
    # (~60s at the 5s idle poll) so the faster poll never hammers charge.sh.
    if [ "$current_online" = "1" ] || [ $((checks % 12)) -eq 0 ]; then
        sh "$APPLY_SCRIPT" --state-only >> "$LOG" 2>&1
    fi

    last_status="$current_status"
    last_online="$current_online"
    checks=$((checks + 1))
    [ $((checks % 200)) -eq 0 ] && { tail -300 "$LOG" > "$LOG.tmp" 2>/dev/null && mv "$LOG.tmp" "$LOG"; }
done

log "Watcher reached check limit, relaunching fresh instance"
WATCHER_SELF_PATH="$MODDIR/charger_watch.sh"
if [ -f "$WATCHER_SELF_PATH" ]; then
    nohup sh "$WATCHER_SELF_PATH" >> "$LOG" 2>&1 &
    log "Relaunched via stable path (PID $!)"
else
    nohup sh "$0" >> "$LOG" 2>&1 &
fi
exit 0
