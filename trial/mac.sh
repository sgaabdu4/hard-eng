#!/bin/bash
# What starts behind which block on this Mac. Only a harmless page of its own is opened.
T=$(find "$HOME/.local/share/hard-eng/tools/agent-browser" -name agent-browser -type f -perm +111 | head -1)
C=$(find "$HOME/.local/share/hard-eng/tools/chrome-headless-shell" -name chrome-headless-shell -type f | head -1)
echo "tool $T"; echo "browser $C"; sw_vers | tr '\n' ' '; echo
ALL='(version 1)(allow default)(deny network*)'
OUT='(version 1)(allow default)(deny network-outbound)(allow network-outbound (remote ip "localhost:*"))(allow network-outbound (remote unix-socket))(deny network-outbound (literal "/private/var/run/mDNSResponder"))(deny mach-lookup (global-name "com.apple.dnssd.service") (global-name-regex #"^com\.apple\.nsurlsessiond"))(deny lsopen)(allow process-exec (literal "/bin/ps") (with no-sandbox))'
d=$(mktemp -d /tmp/he-trial.XXXX); cd "$d"; echo '{}' > c.json; echo '<title>harmless</title><h1>Hello</h1>' > index.html
python3 -m http.server 8123 --bind 127.0.0.1 >/dev/null 2>&1 & H=$!
sleep 1
unset CI GITHUB_ACTIONS; env -i true
look() { # name, profile, args
  local s; s=$(mktemp -d /tmp/hs.XXXX)
  export AGENT_BROWSER_SOCKET_DIR=$s AGENT_BROWSER_NO_WEBMCP=1 AGENT_BROWSER_NO_VERSION_CHECK=1 AGENT_BROWSER_CONFIG=$d/c.json AGENT_BROWSER_PROXY=http://127.0.0.1:9 "AGENT_BROWSER_PROXY_BYPASS=<-loopback>,localhost,127.0.0.0/8" "AGENT_BROWSER_ARGS=--site-per-process$3"
  local box=(); [ -n "$2" ] && box=(sandbox-exec -p "$2")
  echo "== $1"; local a=$SECONDS
  env -u CI "${box[@]}" "$T" --executable-path "$C" --session t --json open http://127.0.0.1:8123/ 2>&1 | head -c 700; echo
  env -u CI "${box[@]}" "$T" --executable-path "$C" --session t --json get title 2>&1 | head -c 300; echo
  env -u CI "${box[@]}" "$T" --executable-path "$C" --session t --json screenshot "$d/$1.png" 2>&1 | head -c 200; echo; ls -l "$d/$1.png" 2>/dev/null
  env -u CI "${box[@]}" "$T" --session t --json close 2>&1 | head -c 100; echo; echo "$((SECONDS-a)) s"
  pkill -f "$C" ; pkill -f "$T"; sleep 1
}
look open ''
look all-denied "$ALL"
look only-this-mac "$OUT"
look only-this-mac-no-own-sandbox "$OUT" ',--no-sandbox'
C="/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"; ls -d "$C"
look chrome-only-this-mac "$OUT"
look chrome-only-this-mac-no-own-sandbox "$OUT" ',--no-sandbox'
echo "== what gets out"
for p in open "$OUT"; do box=(); [ "$p" = open ] || box=(sandbox-exec -p "$p"); echo "-- ${p:0:12}"
  "${box[@]}" curl -sS -m 5 -o /dev/null -w '%{http_code}\n' https://example.com 2>&1
  "${box[@]}" curl -sS -m 5 -o /dev/null -w '%{http_code}\n' http://1.1.1.1 2>&1
  "${box[@]}" curl -sS -m 5 -o /dev/null -w 'local %{http_code}\n' http://127.0.0.1:8123/ 2>&1
  "${box[@]}" curl -sS -m 5 -o /dev/null -w 'localname %{http_code}\n' http://localhost:8123/ 2>&1
  "${box[@]}" python3 -c 'import socket
for f in (lambda: socket.getaddrinfo("example.com",80), lambda: socket.getaddrinfo("localhost",80), lambda: socket.socket(socket.AF_INET,socket.SOCK_DGRAM).sendto(b"x",("8.8.8.8",53)), lambda: socket.create_connection(("192.0.2.1",9),2)):
  try: print("ok", str(f())[:80])
  except Exception as e: print("no", repr(e))' 2>&1
  "${box[@]}" /usr/bin/dscacheutil -q host -a name www.wikipedia.org 2>&1 | head -3
  "${box[@]}" /usr/bin/nc -z -G 2 192.0.2.1 9; echo "nc $?"
  "${box[@]}" ping -c1 -t2 1.1.1.1 2>&1 | tail -1
done
echo "== a block in a block"; sandbox-exec -p "$OUT" sandbox-exec -p "$OUT" /usr/bin/true; echo "exit $?"
echo "== cost"; time (for i in 1 2 3 4 5 6 7 8 9 10; do sandbox-exec -p "$OUT" /usr/bin/true; done)
kill $H
