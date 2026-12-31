#!/bin/sh
# Run under dbus-run-session from a private /tmp/kiba-test-* directory.
set -eu
case "$PWD" in /tmp/kiba-test-*) ;; *) exit 2 ;; esac
export KIBA_DBUS_IDLE_MS=500
"$@" &
pid=$!
trap 'kill "$pid" 2>/dev/null || true' EXIT
name=org.freedesktop.FileManager1
gdbus wait --session --timeout 5 "$name"
call() {
    gdbus call --session --dest "$name" --object-path /org/freedesktop/FileManager1 --method "$name.$1" "$2" ''
}
if [ -n "${KIBA_TEST_STUB:-}" ]; then
    call ShowFolders "['file://$PWD']"
    sleep 0.35
    call ShowItems "['file://$PWD/item%201', 'file://$PWD/item2']"
else
    call ShowFolders '[]'
    sleep 0.35
    call ShowItems '[]'
fi
sleep 0.25
kill -0 "$pid"
echo 'FileManager1 ativo aos 600 ms'
sleep 0.45
if kill -0 "$pid" 2>/dev/null; then echo 'Falha ao encerrar por inatividade'; exit 1; fi
wait "$pid"
trap - EXIT
echo 'FileManager1 encerrou por inatividade'
