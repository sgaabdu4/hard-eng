#!/bin/bash
# Which rules are needed for: names by the second service, opening a link in another program, ps
O='(version 1)(allow default)(deny network-outbound)(allow network-outbound (remote ip "localhost:*"))(allow network-outbound (remote unix-socket))(deny network-outbound (literal "/private/var/run/mDNSResponder"))'
N="$O"'(deny mach-lookup (global-name "com.apple.dnssd.service") (global-name-regex #"^com\.apple\.nsurlsessiond"))(deny lsopen)(allow process-exec (literal "/bin/ps") (with no-sandbox))'
cat > d.c <<'C'
#include <dns_sd.h>
#include <stdio.h>
#include <sys/select.h>
static void cb(DNSServiceRef r,DNSServiceFlags f,uint32_t i,DNSServiceErrorType e,const char*h,const struct sockaddr*a,uint32_t t,void*c){printf("answer error %d\n",e);}
int main(){DNSServiceRef r;int e=DNSServiceGetAddrInfo(&r,0,0,1,"www.wikipedia.org",cb,0);printf("call %d\n",e);if(e)return 1;fd_set s;FD_ZERO(&s);int fd=DNSServiceRefSockFD(r);FD_SET(fd,&s);struct timeval t={4,0};if(select(fd+1,&s,0,0,&t)>0)DNSServiceProcessResult(r);else puts("no answer");}
C
cc d.c -o d
cat > n.swift <<'S'
import Foundation
import Network
let q = DispatchQueue(label: "q"); let s = DispatchSemaphore(value: 0)
let c = NWConnection(host: "example.com", port: 443, using: .tls)
c.stateUpdateHandler = { print("nw \($0)"); if case .ready = $0 { s.signal() } }
c.start(queue: q); _ = s.wait(timeout: .now() + 4)
let t = URLSession(configuration: .background(withIdentifier: "he.trial.\(ProcessInfo.processInfo.processIdentifier)")).downloadTask(with: URL(string: "https://example.com")!); t.resume()
let u = URLSession(configuration: .ephemeral).dataTask(with: URL(string: "https://example.com")!) { d, r, e in print("url \(e == nil ? "OPEN" : "shut")"); s.signal() }; u.resume(); _ = s.wait(timeout: .now() + 6)
sleep(2); print("background received \(t.countOfBytesReceived) state \(t.state.rawValue) error \(String(describing: t.error))")
S
swiftc n.swift -o n 2>&1 | grep error
for p in none "$O" "$N"; do echo "== ${#p}"; b=(sandbox-exec -p "$p"); [ "$p" = none ] && b=()
"${b[@]}" ./d; "${b[@]}" ./n 2>&1 | cut -c1-250
"${b[@]}" /bin/ps -p 1 | tail -1; echo "ps $?"; "${b[@]}" /usr/bin/open -g http://127.0.0.1:1/ 2>&1 | head -2; echo "open ${PIPESTATUS[0]}"
done
