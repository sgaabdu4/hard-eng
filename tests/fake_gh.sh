#!/bin/sh
# Stands in for `gh`: $GH_WORLD holds what GitHub has, and `calls` each call.
all="$*"
echo "$*" >>"$GH_WORLD/calls"
refuse() {
    echo "{\"message\": \"$1\", \"status\": \"$2\"}"
    exit 1
}
# A repository says what the file `is` in it says, else that it is private.
tell() {
    kind=$(cat "$GH_WORLD/$1.git/is" 2>/dev/null || echo private)
    private=true
    [ "$kind" != public ] || private=false
    name=$(cat "$GH_WORLD/$1.git/named" 2>/dev/null || echo "$1")
    # The kind can change between two questions.
    [ ! -e "$GH_WORLD/turns" ] || mv "$GH_WORLD/turns" "$GH_WORLD/$1.git/is"
    echo "{\"full_name\": \"$name\", \"private\": $private, \"visibility\": \"$kind\", \"clone_url\": \"https://github.com/$1.git\", \"ssh_url\": \"git@github.com:$1.git\"}"
}
[ ! -e "$GH_WORLD/signed-out" ] || exit 4
if [ -e "$GH_WORLD/no-network" ]; then
    echo "error connecting to api.github.com" >&2
    exit 1
fi
case "$*" in
    "config get git_protocol"*) echo ssh ;;
    "api --hostname github.com "*) ;;
    *) refuse "asked of another host" 400 ;;
esac
case "$*" in
    "config get git_protocol"*) ;;
    *" user") echo '{"login": "me"}' ;;
    *"POST orgs/me/"*) refuse "Not Found" 404 ;;
    *"POST user/repos"* | *"POST orgs/"*)
        name=${all#*name=}
        owner=me
        case "$*" in *"POST orgs/"*) owner=${all#*POST orgs/} owner=${owner%%/*} ;; esac
        repo=$owner/${name%% *}
        git init -q --bare --object-format=sha1 "$GH_WORLD/$repo.git"
        case "$*" in *private=true*) ;; *) echo public >"$GH_WORLD/$repo.git/is" ;; esac
        # It was made, and the answer is lost.
        [ ! -e "$GH_WORLD/lost" ] || exit 1
        [ ! -e "$GH_WORLD/makes" ] || cp "$GH_WORLD/makes" "$GH_WORLD/$repo.git/is"
        tell "$repo"
        ;;
    *"--method PUT repos/"*/protection*)
        [ ! -e "$GH_WORLD/free" ] || refuse "Upgrade to GitHub Pro or make this repository public to enable this feature." 403
        : >"$GH_WORLD/protected"
        echo '{}'
        ;;
    */protection)
        [ ! -e "$GH_WORLD/broken" ] || refuse "Server Error" 500
        [ -e "$GH_WORLD/protected" ] || refuse "Branch not protected" 404
        echo '{}'
        ;;
    *" repos/"*)
        repo=${all#* repos/}
        [ -e "$GH_WORLD/$repo.git" ] || refuse "Not Found" 404
        tell "$repo"
        ;;
    *) refuse "Not Found" 404 ;;
esac
