(() => {
  // Nothing would let the requests of a frame go, so only those of the page are held.
  if (window !== window.top) return;
  const QUIET = 300;
  const LONGEST = 5000;
  const queue = [];
  // A page that a script of an opened page opens holds nothing, as the step that it ends is over.
  const OPEN = "hard-eng-open";
  const opened = performance.getEntriesByType("navigation")[0]?.type;
  const byPage = opened === "reload" || document.referrer !== "";
  const mark = (isOpen) => {
    try {
      if (isOpen) sessionStorage.setItem(OPEN, "");
      else sessionStorage.removeItem(OPEN);
    } catch {
      // An empty page has no storage.
    }
  };
  let isHolding = !AFTER_SIGN_IN;
  try {
    isHolding ||= sessionStorage.getItem("hard-eng-hold") !== null;
    if (byPage && sessionStorage.getItem(OPEN) !== null) isHolding = false;
    else mark(false);
  } catch {
    // An empty page has no storage, and it asks for no data.
  }
  let isFailing = false;
  let active = 0;
  let changed = performance.now();
  let until = 0;
  let failures = 0;
  const touch = () => {
    changed = performance.now();
  };
  const page = () => window[Symbol.for("hard-eng")];
  const fails = (stop) => {
    page()?.tried();
    stop();
  };
  const hand = (start, stop) => {
    const one = { start, stop };
    if (isFailing) fails(stop);
    else if (isHolding) queue.push(one);
    else start();
    return one;
  };
  /** True when the request still waited. */
  const drop = (one) => {
    const at = queue.indexOf(one);
    if (at >= 0) queue.splice(at, 1);
    return at >= 0;
  };
  /** A failed answer comes in a task of its own, as that of a network does. */
  const soon = (work) => {
    const { port1, port2 } = new MessageChannel();
    port1.onmessage = work;
    port2.postMessage(0);
  };
  const begin = () => {
    active += 1;
  };
  const end = () => {
    active -= 1;
    touch();
  };
  const realFetch = window.fetch;
  /** Code that a router gets before anyone asks for its page is no data, so it is not held. */
  const isPrefetch = (input, init) => {
    const asked = new Headers(init?.headers ?? input?.headers);
    const { searchParams } = new URL(input?.url ?? input, location.href);
    const purpose = asked.get("purpose") ?? asked.get("sec-purpose");
    return searchParams.has("_rsc") || asked.has("next-router-prefetch") || purpose === "prefetch";
  };
  /** The engine and the fonts that a Flutter page fetches are parts of its program and no data. Its loader sets `_flutter`. */
  const isProgram = (input) =>
    window._flutter !== undefined &&
    /\.(wasm|woff2?|ttf|otf)$|\/(Asset|Font)Manifest\.(bin|json|bin\.json)$/.test(new URL(input?.url ?? input, location.href).pathname);
  window.fetch = (input, init) => {
    const signal = init?.signal ?? input?.signal;
    let isFree = signal?.aborted;
    let isPart = false;
    try {
      isPart = isProgram(input);
      isFree ||= isPrefetch(input, init);
    } catch {
      // The browser answers an address that it cannot read.
      isFree = true;
    }
    if (isFree) return realFetch.call(window, input, init);
    return new Promise((done, failed) => {
      const count = () => {
        if (!signal?.aborted) failures += 1;
      };
      const start = () => {
        begin();
        realFetch
          .call(window, input, init)
          .then(
            (reply) => {
              if (!reply.ok && reply.type !== "opaque") count();
              done(reply);
            },
            (why) => {
              count();
              failed(why);
            },
          )
          .finally(end);
      };
      if (isPart) {
        start();
        return;
      }
      const one = hand(start, () => failed(new TypeError("Failed to fetch")));
      signal?.addEventListener(
        "abort",
        () => {
          drop(one);
          failed(signal.reason);
        },
        { once: true },
      );
    });
  };
  const request = XMLHttpRequest.prototype;
  const { open, send, abort } = request;
  const later = new WeakSet();
  const waits = new WeakMap();
  request.open = function (...words) {
    drop(waits.get(this));
    if (words[2] === false) later.delete(this);
    else later.add(this);
    return open.apply(this, words);
  };
  request.abort = function () {
    // The browser has not seen a request that waits here, so it tells of no end of it.
    if (!drop(waits.get(this))) return abort.call(this);
    for (const type of ["abort", "loadend"]) this.dispatchEvent(new ProgressEvent(type));
  };
  request.send = function (body) {
    if (!later.has(this)) {
      send.call(this, body);
      return;
    }
    if (queue.includes(waits.get(this))) throw new DOMException("The request is sent already", "InvalidStateError");
    const start = () => {
      begin();
      let isAborted = false;
      this.addEventListener(
        "abort",
        () => {
          isAborted = true;
        },
        { once: true },
      );
      this.addEventListener(
        "loadend",
        () => {
          if (!isAborted && (this.status === 0 || this.status >= 400)) failures += 1;
          end();
        },
        { once: true },
      );
      send.call(this, body);
    };
    const stop = () =>
      soon(() => {
        Object.defineProperty(this, "readyState", { configurable: true, value: 4 });
        Object.defineProperty(this, "status", { configurable: true, value: 0 });
        for (const type of ["readystatechange", "error", "loadend"]) this.dispatchEvent(new ProgressEvent(type));
      });
    waits.set(this, hand(start, stop));
  };
  new MutationObserver(touch).observe(document, { subtree: true, childList: true, characterData: true });
  const timed = (type, more) => {
    const all = [];
    new PerformanceObserver((list) => all.push(...list.getEntries())).observe({ type, ...more });
    return all;
  };
  // Each header, menu and main content that was there at some moment of the start.
  const framed = new Set();
  const FRAME = "header, nav, main";
  new MutationObserver((list) => {
    for (const node of list.flatMap((one) => [...one.addedNodes]).filter((one) => one.nodeType === 1)) {
      for (const part of [node, ...node.querySelectorAll(FRAME)]) {
        if (framed.size < 50 && part.matches(FRAME)) framed.add(part);
      }
    }
  }).observe(document, { subtree: true, childList: true });
  const go = (all) => {
    touch();
    until = performance.now() + LONGEST;
    for (const one of all) {
      try {
        one.start();
      } catch (why) {
        reportError(why);
      }
    }
  };
  Object.defineProperty(window, "hardEngFlow", {
    value: {
      waiting: () => queue.length,
      framed: () => [...framed],
      /** The page as the server sends it. */
      sent: async () => {
        const reply = await realFetch.call(window, location.href, { headers: { accept: "text/html" } });
        return reply.ok ? reply.text() : "";
      },
      failures: () => failures,
      release: () => go(queue.splice(0)),
      open: () => {
        isHolding = false;
        mark(true);
        go(queue.splice(0));
      },
      hold: () => {
        isHolding = true;
        mark(false);
        until = performance.now() + LONGEST;
      },
      fail: () => {
        isFailing = true;
        page()?.fail();
        touch();
        until = performance.now() + LONGEST;
        for (const one of queue.splice(0)) fails(one.stop);
      },
      /** No answer is on its way and the page no longer changes, or it never stops changing. */
      isQuiet: () => (active === 0 && performance.now() - changed > QUIET) || performance.now() > (until || LONGEST),
      taps: timed("event", { durationThreshold: 16 }),
      frames: timed("long-animation-frame"),
      seen: {},
    },
  });
})();
