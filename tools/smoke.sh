#!/usr/bin/env bash
# 앱을 하나씩 켜서 15초 동안 죽지 않는지 봅니다. CI가 배포 묶음을 확인할 때 씁니다.
set -u
for app in "$@"; do
  "$app" > smoke.log 2>&1 &
  pid=$!
  sleep 15
  if kill -0 "$pid" 2>/dev/null; then
    echo "정상 실행: $app"
    kill "$pid"
    wait "$pid" 2>/dev/null
  else
    echo "15초 안에 종료됨: $app"
    cat smoke.log
    exit 1
  fi
  cat smoke.log
done
