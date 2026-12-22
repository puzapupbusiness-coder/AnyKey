#!/bin/bash
# Uses the app on an emulator the way a person would: ./android/test.sh app.apk
set -eu
ID=io.github.puzapupbusiness_coder.anykey
mkdir -p shots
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
recent() { adb shell dumpsys input | grep -c "MotionEvent.*$1" || true; }
fail() { echo "FAILED: $1"; adb logcat -d | grep -iE "anykey|AndroidRuntime" | tail -60; exit 1; }

adb shell am start -n "$ID/.MainActivity"
shot 1-setup 5
adb shell settings put secure enabled_accessibility_services "$ID/$ID.MacroService"
adb shell settings put secure accessibility_enabled 1
shot 2-panel 5
tap 210 -33      # Start: shows the target first
shot 3-target
tap 210 -33      # Start
shot 4-running 2
adb shell dumpsys input | grep -A12 RecentQueue | tail -12
bubble           # stops
bubble           # opens the panel
shot 5-count
tap 258 58       # Record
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
adb shell settings put system accelerometer_rotation 0
adb shell settings put system user_rotation 1
shot 10-landscape 3
adb logcat -d -b crash | grep -q "$ID" && fail "the app crashed"
adb shell pidof "$ID" || fail "the app is not running"
echo "AnyKey log:"; adb logcat -d | grep -iE "anykey" | tail -30
# Small copies in the log, readable without downloading anything.
for f in shots/*.png; do echo "IMG $f $(ffmpeg -v error -i "$f" -vf scale=-2:640 -q:v 6 -f mjpeg - | base64 -w0)"; done
