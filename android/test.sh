#!/bin/bash
# Uses the app on an emulator the way a person would: ./android/test.sh app.apk
set -eu
ID=io.github.puzapupbusiness_coder.anykey
mkdir -p shots
# Small copies in the log, readable without downloading anything.
images() {
  convert -version > /dev/null || return 0
  for f in shots/*.png; do echo "IMG $f $(convert "$f" -resize x640 -quality 55 jpg:- | base64 -w0)"; done
}
trap images EXIT
adb root > /dev/null # to put a task in place later
sleep 3
adb wait-for-device
# Google services restart themselves two minutes after the first start and take apps with them.
adb shell pm disable-user --user 0 com.google.android.gms
adb shell settings put global hide_error_dialogs 1 # "Launcher isn't responding" on slow machines
adb install -r "$1"
adb logcat -c
read -r W H < <(adb shell wm size | tail -1 | sed 's/.*: //; s/x/ /')
D=$(adb shell wm density | tail -1 | sed 's/.*: //')
dp() { echo $(($1 * D / 160)); }
PW=$(dp 316) PH=$(dp 546)
PX=$(((W - PW) / 2)) PY=$(((H - PH) / 3))
shot() { sleep "${2:-1.5}"; adb exec-out screencap -p > "shots/$1.png"; }
# A place in the panel, in the page's own units; negative y counts from the bottom.
tap() { local y=$(dp "$2"); [ "$2" -lt 0 ] && y=$((PH + y)); adb shell input tap $((PX + $(dp "$1"))) $((PY + y)); sleep 1; }
bubble() { adb shell input tap $((W - $(dp 32))) $((($(dp 52) / 2) + (H - $(dp 52)) * 4 / 10)); sleep 1.5; }
# The system may restart the app together with Google services; waits until it stays up.
settled() {
  local before="" now="" same=0
  for _ in $(seq 30); do
    now=$(adb shell pidof "$ID" || true)
    [ -n "$now" ] && [ "$now" = "$before" ] && same=$((same + 1)) || same=0
    [ $same -ge 6 ] && return
    before=$now
    sleep 1
  done
}
fail() { echo "FAILED: $1"; adb logcat -d | grep -iE "anykey|AndroidRuntime" | tail -60
  echo "Killed:"; adb logcat -d -b events | grep -E "am_kill|am_proc_died|am_crash|am_force_stop" | tail -20
  adb logcat -d | grep -E "Killing|Force stopping|FontsProvider|FontLog|has died" | tail -20; exit 1; }

adb shell am start -n "$ID/.MainActivity"
shot 1-setup 5
adb shell settings put secure enabled_accessibility_services "$ID/$ID.MacroService"
adb shell settings put secure accessibility_enabled 1
shot 2-panel 5
tap 210 -33      # Start: shows the target first
shot 3-target
tap 210 -33      # Start
shot 4-running 2
adb shell dumpsys input | grep -A12 RecentQueue | grep -q "deviceId=-1.*TOUCHSCREEN" || fail "no taps arrive"
bubble           # stops
bubble           # opens the panel
shot 5-count
tap 193 58       # Record, the third of four tabs
tap 158 160      # Start recording
adb shell input swipe 300 900 700 1300 400
sleep 1.5
adb shell input tap 500 700
shot 6-recording
bubble           # stops and opens the panel
shot 7-recorded
tap 210 -33      # Play
shot 8-playing 3
bubble
bubble
shot 9-played

# A task, saved before the start so that the panel shows it.
F=/data/data/$ID/files/settings.json
adb shell am force-stop "$ID"
cat > task.json <<'J'
{"lang":"en","task":{"limitOn":true,"limit":2,"prompt":"open Settings, scroll and long press","steps":[
{"do":"open","target":"settings"},{"do":"wait","ms":2500},{"do":"swipe","dir":"up"},{"do":"wait","ms":500},
{"do":"key","keys":["KeyW"]},{"do":"swipe","dir":"down"},{"do":"wait","ms":1500}]}}
J
adb push task.json "$F" > /dev/null
adb shell "chown \$(stat -c %u:%g /data/data/$ID) $F; restorecon $F"
adb shell settings put secure enabled_accessibility_services '""'
adb shell settings put secure enabled_accessibility_services "$ID/$ID.MacroService"
adb shell settings put secure accessibility_enabled 1
settled
sleep 6          # the page loads slowly right after a restart
tap 264 58       # Task, the last tab
sleep 2
tap 264 58
shot 10-task
adb logcat -c
tap 210 -33      # Start
shot 11-task-running 3
adb shell dumpsys window | grep mCurrentFocus | grep -q com.android.settings || fail "the task did not open Settings"
sleep 14
adb logcat -d -s AnyKey | grep -q "task: 2 rounds" || fail "the task did not finish"
bubble
shot 12-task-done
adb shell settings put system accelerometer_rotation 0
adb shell settings put system user_rotation 1
shot 13-landscape 3
adb logcat -d -b crash | grep -q "$ID" && fail "the app crashed"

echo "AnyKey log:"; adb logcat -d | grep -iE "anykey" | tail -30
