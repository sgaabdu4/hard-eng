(() => {
  const QUIET = 300;
  const LONGEST = 5000;
  const queue = [];
  let isHolding = !AFTER_SIGN_IN;
  try {
    isHolding ||= sessionStorage.getItem("hard-eng-hold") !== null;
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
  const hand = (start, stop) => {
    if (isFailing) stop();
    else if (isHolding) queue.push({ start, stop });
    else start();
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
  window.fetch = (input, init) =>
    isPrefetch(input, init)
      ? realFetch.call(window, input, init)
      : new Promise((done, failed) => {
      const signal = init?.signal ?? input?.signal;
      signal?.addEventListener("abort", () => failed(signal.reason), { once: true });
      const start = () => {
        begin();
        realFetch
          .call(window, input, init)
          .then(
            (reply) => {
              if (!reply.ok && reply.type !== "opaque") failures += 1;
              done(reply);
            },
            (why) => {
              failures += 1;
              failed(why);
            },
          )
          .finally(end);
      };
      hand(start, () => failed(new TypeError("Failed to fetch")));
    });
  const request = XMLHttpRequest.prototype;
  const { open, send } = request;
  const later = new WeakSet();
  request.open = function (...words) {
    if (words[2] === false) later.delete(this);
    else later.add(this);
    return open.apply(this, words);
  };
  request.send = function (body) {
    if (!later.has(this)) {
      send.call(this, body);
      return;
    }
    const start = () => {
      begin();
      this.addEventListener(
        "loadend",
        () => {
          if (this.status === 0 || this.status >= 400) failures += 1;
          end();
        },
        { once: true },
      );
      send.call(this, body);
    };
    const stop = () => {
      Object.defineProperty(this, "readyState", { configurable: true, value: 4 });
      Object.defineProperty(this, "status", { configurable: true, value: 0 });
      for (const type of ["readystatechange", "error", "loadend"]) this.dispatchEvent(new ProgressEvent(type));
    };
    hand(start, stop);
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
    for (const one of all) one.start();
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
        go(queue.splice(0));
      },
      hold: () => {
        isHolding = true;
        until = performance.now() + LONGEST;
      },
      fail: () => {
        isFailing = true;
        touch();
        until = performance.now() + LONGEST;
        for (const one of queue.splice(0)) one.stop();
      },
      /** No answer is on its way and the page no longer changes, or it never stops changing. */
      isQuiet: () => (active === 0 && performance.now() - changed > QUIET) || performance.now() > (until || LONGEST),
      taps: timed("event", { durationThreshold: 16 }),
      frames: timed("long-animation-frame"),
      seen: {},
    },
  });
})();
