#!/bin/sh
# Removes the folders `run.<process>` of test runs that no longer live, also those that a test closed to everyone.
for run in "$1"/run.*; do
    if [ ! -d "$run" ] || kill -0 "${run##*.}" 2>/dev/null; then continue; fi
    find "$run" -type d ! -perm -700 -exec chmod u+rwx {} \; 2>/dev/null
    rm -rf -- "$run"
done
