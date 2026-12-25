(() => {
  const DEEP = 5;
  const MOST = 2000;
  const LONG = 10000;
  const KINDS = { SCRIPT: "script", STYLE: "stylesheet", LINK: "stylesheet", IMG: "image", IMAGE: "image", INPUT: "image" };
  const POLICIES = { script: "script", style: "stylesheet", img: "image", font: "font" };
  const SOON_AFTER = 2000;
  const kept = { objects: [], refused: [], open: 0, writes: 0, soon: new Set() };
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
  let left = MOST;
  const text = (value, depth = 0) => {
    left -= 1;
    if (value instanceof Error) return `${value.name}: ${value.message}`;
    if (typeof value === "function") return "function";
    if (typeof value !== "object" || value === null) return typeof value === "string" ? JSON.stringify(value.slice(0, LONG)) : String(value);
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
      kept.objects.push(values.map((value) => text(value)).join(" ").slice(0, LONG));
  };
  const refuse = (kind, address) => {
    if (kept.refused.length < MOST) kept.refused.push({ kind, address: address.slice(0, LONG) });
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
