#!/bin/bash
# Installs the newest signed file, opens it and turns its service on.
ID=io.github.puzapupbusiness_coder.anykey
APK=$(ls -d */AnyKey-Android.apk | sort -V | tail -1)
img() { sleep "$2"; adb exec-out screencap -p > "$1.png"; echo "IMG shots/$1.png $(convert "$1.png" -resize x640 -quality 55 jpg:- | base64 -w0)"; }
OLD=$(ls -d */AnyKey-Android.apk | sort -V | tail -2 | head -1)
[ "$OLD" = "$APK" ] || adb install "$OLD" || exit 1
adb install -r "$APK" || exit 1
adb shell dumpsys package "$ID" | grep -m1 versionName
adb logcat -c
adb shell am start -W -n "$ID/.MainActivity"
img 1-open 8
adb shell settings put secure enabled_accessibility_services "$ID/$ID.MacroService"
adb shell settings put secure accessibility_enabled 1
img 2-panel 10
read -r W H < <(adb shell wm size | tail -1 | sed 's/.*: //; s/x/ /')
D=$(adb shell wm density | tail -1 | sed 's/.*: //')
PX=$(((W - 316 * D / 160) / 2)) PY=$(((H - 546 * D / 160) / 3))
adb shell input tap $((PX + 264 * D / 160)) $((PY + 58 * D / 160))
img 3-task 3
adb shell dumpsys package com.google.android.webview | grep -m1 versionName
adb shell dumpsys package com.android.webview | grep -m1 versionName
adb logcat -d | grep -E "AndroidRuntime|chromium.*(Error|ERROR)|AnyKey" | tail -30
adb shell pidof "$ID" || { echo "FAILED: not running"; exit 1; }
! adb logcat -d -b crash | grep -q "$ID"
