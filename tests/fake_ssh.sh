#!/bin/sh
# Stands in for the way to github.com: the last word is the program of Git with a repository in $GH_WORLD.
for word in "$@"; do last=$word; done
cd "$GH_WORLD" && eval "$last"
