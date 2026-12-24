# Device profile worksheet

The supplied original VOLTRIX source identifies these exact controls:

| Control | Original path | Rust behavior |
|---|---|---|
| Requested current | `/sys/class/power_supply/battery/constant_charge_current` | Requests 13,400 / 5,000 / 1,500 mA as µA; only for detected PD/DCP/SDP/QC chargers; skips Samsung/AFC and unknown types. |
| Charge limit stop/resume | `/sys/class/qcom-battery/input_suspend` | Uses `1` to suspend and `0` to allow charging, with the original 5% hysteresis. Restores only a value VOLTRIX recorded and still owns. |
| Charge-level intent | `/sys/class/power_supply/battery/charge_control_limit` | Writes 16 / 12 / 5 only when the old `level_calibration` file contains a known direction. Does not run the original active current-sampling calibration. |

Before relying on charging controls on a different ROM/device, run `voltrixctl diagnose` and verify that the nodes exist, are writable, and accept the expected units/values. Kernel/vendor thermal protection and the original vendor throttle nodes are deliberately not modified by the Rust port.
