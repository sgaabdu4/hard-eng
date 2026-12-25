(() => {
  const DEEP = 5;
  const MOST = 2000;
  const LONG = 10000;
  const KINDS = { SCRIPT: "script", STYLE: "stylesheet", LINK: "stylesheet", IMG: "image", IMAGE: "image", INPUT: "image" };
  const POLICIES = { script: "script", style: "stylesheet", img: "image", font: "font" };
  const SOON_AFTER = 2000;
  const kept = { objects: [], refused: [], open: 0, writes: 0, soon: new Set(), unload: false };
  Object.defineProperty(window, Symbol.for("hard-eng"), { value: kept });
  // A sign-in can be written to the database of the page long after its last request.
  const count = (target, ends) => {
    let isOpen = true;
    kept.open += 1;
    const end = () => {
      if (isOpen) kept.open -= 1;
      isOpen = false;
    };
    for (const name of ends) target.addEventListener(name, end);
    return target;
  };
  const wrap = (owner, name, after) => {
    if (!owner) return;
    owner[name] = new Proxy(owner[name], {
      apply: (target, own, values) => after(Reflect.apply(target, own, values)),
    });
  };
  wrap(window.IDBFactory?.prototype, "open", (request) => count(request, ["success", "error"]));
  wrap(window.IDBDatabase?.prototype, "transaction", (work) => count(work, ["complete", "abort"]));
  for (const name of ["add", "put"]) {
    wrap(window.IDBObjectStore?.prototype, name, (request) => {
      request.addEventListener("success", () => {
        kept.writes += 1;
      });
      return request;
    });
  }
  // A page can save its sign-in from a timer.
  const [timer, noTimer] = [window.setTimeout, window.clearTimeout];
  window.setTimeout = (work, time, ...values) => {
    if (!(time <= SOON_AFTER) || typeof work !== "function") return timer(work, time, ...values);
    const id = timer((...all) => {
      kept.soon.delete(id);
      Reflect.apply(work, window, all);
    }, time, ...values);
    kept.soon.add(id);
    return id;
  };
  window.clearTimeout = (id) => {
    kept.soon.delete(id);
    noTimer(id);
  };
  // The views of a page while its data does not come, or fails.
  const [view, at] = VIEW;
  if (view !== "" && location.pathname === at) {
    kept.isView = true;
    const fails = view !== "data-waits";
    const later = window.setTimeout.bind(window);
    // A timer that the page sets after a failure can ask for the data again.
    const SHORT = 100;
    const timers = new Set();
    let hasFailed = false;
    for (const [set, clear, isOnce] of [["setTimeout", "clearTimeout", true], ["setInterval", "clearInterval", false]]) {
      const [begin, end] = [window[set], window[clear]];
      window[set] = (work, time, ...values) => {
        if (!hasFailed || !(time >= SHORT) || typeof work !== "function") return begin(work, time, ...values);
        kept.mayAskAgain = true;
        const id = begin((...all) => {
          if (isOnce) timers.delete(id);
          work(...all);
        }, time, ...values);
        timers.add(id);
        return id;
      };
      window[clear] = (id) => {
        timers.delete(id);
        end(id);
      };
    }
    window.fetch = () => {
      kept.tried = performance.now();
      if (!fails) return new Promise(() => {});
      hasFailed = true;
      return Promise.reject(new TypeError("Failed to fetch"));
    };
    const open = XMLHttpRequest.prototype.open;
    XMLHttpRequest.prototype.open = function (...values) {
      delete this.readyState;
      return Reflect.apply(open, this, values);
    };
    XMLHttpRequest.prototype.send = function () {
      kept.tried = performance.now();
      if (!fails) return;
      later(() => {
        hasFailed = true;
        Object.defineProperty(this, "readyState", { value: XMLHttpRequest.DONE, configurable: true });
        this.dispatchEvent(new Event("readystatechange"));
        for (const name of ["error", "loadend"]) this.dispatchEvent(new ProgressEvent(name));
      });
    };
    // Data libraries ask again after 1, 2 and 4 seconds before they give up.
    const [GAP, SOON, MOST_WAIT] = [4500, 300, 15000];
    kept.quiet = async () => {
      const last = performance.now() + MOST_WAIT;
      const tried = () => kept.tried ?? -GAP;
      while (performance.now() < Math.min(last, tried() + (timers.size > 0 ? GAP : SOON))) {
        await new Promise((done) => later(done, SHORT));
      }
      return "quiet";
    };
  }
  let seed = 1;
  // Each opening of a page then gets the same values, in the same order.
  Math.random = () => {
    seed = (seed + 0x6d2b79f5) | 0;
    let mixed = Math.imul(seed ^ (seed >>> 15), 1 | seed);
    mixed = (mixed + Math.imul(mixed ^ (mixed >>> 7), 61 | mixed)) ^ mixed;
    return ((mixed ^ (mixed >>> 14)) >>> 0) / 4294967296;
  };
  // The cut can fall inside a letter of two units, and half a letter is no text that the browser tool passes on.
  const cut = (value) => value.slice(0, LONG).toWellFormed();
  let left = MOST;
  const text = (value, depth = 0) => {
    left -= 1;
    if (value instanceof Error) return `${value.name}: ${value.message}`;
    if (typeof value === "function") return "function";
    if (typeof value !== "object" || value === null) return typeof value === "string" ? JSON.stringify(cut(value)) : String(value);
    if (value instanceof Node) return value.nodeName;
    if (depth === DEEP || left < 0) return "...";
    const inner = (name) => {
      try {
        return `${name}:${text(value[name], depth + 1)}`;
      } catch {
        return `${name}:?`;
      }
    };
    return `{${Object.keys(value).sort().slice(0, Math.max(left, 0)).map(inner).join(",")}}`;
  };
  const isPlain = (value) => typeof value === "object" && value !== null && !(value instanceof Error);
  const keep = (values) => {
    left = MOST;
    if (values.some(isPlain) && kept.objects.length < MOST)
      kept.objects.push(cut(values.map((value) => text(value)).join(" ")));
  };
  const refuse = (kind, address) => {
    if (kept.refused.length < MOST) kept.refused.push({ kind, address: cut(address) });
  };
  const addressOf = (element) => element.currentSrc || element.src || element.href;
  const failed = ({ target }) => {
    const kind = KINDS[String(target?.nodeName).toUpperCase()];
    if (!kind || (target.relList && !target.relList.contains("stylesheet"))) return;
    const address = addressOf(target);
    refuse(kind, typeof address === "string" && address !== "" ? address : "inline");
  };
  const forbidden = (event) => {
    // A page may ask if it can make code of a text, and catch the answer.
    if (event.disposition !== "enforce" || !/^(inline$|https?:)/.test(event.blockedURI)) return;
    refuse(POLICIES[event.effectiveDirective.split("-")[0]] ?? "data", event.blockedURI);
  };
  EventTarget.prototype.addEventListener = new Proxy(EventTarget.prototype.addEventListener, {
    apply(target, owner, values) {
      if (values[0] === "unload" && (owner === window || owner === undefined)) kept.unload = true;
      return Reflect.apply(target, owner, values);
    },
  });
  // Chrome no longer keeps this handler, so only the write tells of it.
  const handler = Object.getOwnPropertyDescriptor(window, "onunload");
  if (handler?.configurable) {
    Object.defineProperty(window, "onunload", {
      ...handler,
      set(value) {
        if (typeof value === "function") kept.unload = true;
        handler.set.call(this, value);
      },
    });
  }
  addEventListener("error", failed, { capture: true });
  addEventListener("securitypolicyviolation", forbidden, { capture: true });
  addEventListener("error", (event) => keep([event.error]));
  addEventListener("unhandledrejection", (event) => keep([event.reason]));
  const log = console.error;
  console.error = new Proxy(log, {
    apply(target, owner, values) {
      keep(values);
      return Reflect.apply(target, owner, values);
    },
  });
})();
// A page timer or frame runs only for the first second of its chain, so the audit and its parts read one moment.
(() => {
  const HORIZON = 1000;
  const FRAME = 16;
  const timers = new Set();
  const frames = new Set();
  const { setTimeout: real, requestAnimationFrame: realFrame } = window;
  let now = 0;
  // While a sign-in runs, an element is awaited or a page tries its data again, each timer runs.
  let isFree = window[Symbol.for("hard-eng")].isView === true;
  const later = [];
  // The scripts of the browser tool have no address, so their timers are left alone.
  const isOfPage = () => new Error().stack.includes(`${location.protocol}//`);
  const run = (at, callback, values) => {
    const was = now;
    now = at;
    try {
      callback(...values);
    } finally {
      now = was;
    }
  };
  for (const name of ["setTimeout", "setInterval"]) {
    const start = window[name];
    window[name] = (callback, delay, ...values) => {
      if (typeof callback !== "function" || !isOfPage()) return start.call(window, callback, delay, ...values);
      const step = Math.max(Number(delay) || 0, 1);
      let due = now + step;
      const id = start.call(
        window,
        () => {
          const at = due;
          if (at > HORIZON && !isFree) {
            if (name === "setTimeout") later.push(() => run(at, callback, values));
            return;
          }
          if (name === "setInterval") due += step;
          if (name === "setTimeout" || due > HORIZON) timers.delete(id);
          run(at, callback, values);
        },
        delay,
      );
      if (due <= HORIZON) timers.add(id);
      return id;
    };
  }
  for (const [name, live] of [["clearTimeout", timers], ["clearInterval", timers], ["cancelAnimationFrame", frames]]) {
    const stop = window[name];
    window[name] = (id) => {
      live.delete(id);
      stop.call(window, id);
    };
  }
  window.requestAnimationFrame = (callback) => {
    if (!isOfPage()) return realFrame.call(window, callback);
    const due = now + FRAME;
    if (due > HORIZON && !isFree) {
      later.push(() => window.requestAnimationFrame(callback));
      return realFrame.call(window, () => {});
    }
    const id = realFrame.call(window, (time) => {
      frames.delete(id);
      run(due, callback, [time]);
    });
    frames.add(id);
    return id;
  };
  window[Symbol.for("hard-eng")].freeTimers = () => {
    isFree = true;
    later.splice(0).forEach((next) => next());
  };
  window[Symbol.for("hard-eng")].timersDone = () => {
    isFree = false;
    return new Promise((done) => {
      let left = 300;
      const look = () => {
        if (timers.size + frames.size === 0 || left-- === 0) done();
        else real.call(window, look, 10);
      };
      look();
    });
  };
})();
