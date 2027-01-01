(() => {
  const DEEP = 5;
  const MOST = 2000;
  const LONG = 10000;
  const KINDS = {
    SCRIPT: "script",
    STYLE: "stylesheet",
    LINK: "stylesheet",
    IMG: "image",
    IMAGE: "image",
    INPUT: "image",
  };
  const POLICIES = { script: "script", style: "stylesheet", img: "image", font: "font" };
  const kept = {
    objects: [],
    refused: [],
    open: 0,
    writes: 0,
    unload: false,
    clicked: new WeakSet(),
    isClicked: false,
    workers: [],
    held: new Set(),
  };
  Object.defineProperty(window, Symbol.for("hard-eng"), { value: kept });
  // An intro that holds a part back is timed by its own delay and length, whenever the audit or its style comes.
  (() => {
    kept.intros = new Map();
    const isHidden = (frame) => frame?.opacity === "0" || frame?.visibility === "hidden";
    kept.intro = (animations) => {
      for (const animation of animations) {
        const { effect, timeline, playState } = animation;
        if (!(timeline instanceof DocumentTimeline) || !effect?.target || effect.pseudoElement)
          continue;
        const { delay, duration, endTime, fill, direction } = effect.getComputedTiming();
        const isHeld = delay <= 0 || fill === "backwards" || fill === "both";
        if (playState === "paused" || endTime === Infinity || !isHeld) continue;
        // The first round of a reversed animation starts at its last frame.
        const isReversed = direction === "reverse" || direction === "alternate-reverse";
        const frames = effect.getKeyframes();
        if (isReversed) frames.reverse();
        if (!isHidden(frames[0])) continue;
        let last = 0;
        while (isHidden(frames[last + 1])) last += 1;
        const { computedOffset } = frames[last];
        const shownAt = delay + (isReversed ? 1 - computedOffset : computedOffset) * duration;
        if (shownAt > 3000) kept.intros.set(animation, { target: effect.target, shownAt });
      }
    };
    // An animation that ends before the audit leaves no trace, so each is read when it comes.
    for (const name of ["animationstart", "transitionrun"]) {
      addEventListener(name, ({ target }) => kept.intro(target.getAnimations?.() ?? []), {
        capture: true,
      });
    }
    document.addEventListener("readystatechange", () => kept.intro(document.getAnimations()));
  })();
  // Where each part stands at some moments of the start. A part that then stands elsewhere has jumped.
  (() => {
    const [MOST_LOOKS, MOST_PARTS] = [6, 3000];
    // A person does not see a smaller move or part. While a font loads, its text takes another room.
    const [LEAST_MOVE, FONT_MOVE, LEAST_PART] = [32, 100, 16];
    const views = [];
    const isShown = (element) =>
      element.checkVisibility({ visibilityProperty: true, opacityProperty: true });
    /** The place in the page with no transform and no scroll, so motion that moves nothing else counts as standing. */
    const placeOf = (element) => {
      let [left, top] = [element.offsetLeft, element.offsetTop];
      for (let at = element.offsetParent; at; at = at.offsetParent) {
        left += at.offsetLeft + at.clientLeft;
        top += at.offsetTop + at.clientTop;
      }
      return { left, top, width: element.offsetWidth, height: element.offsetHeight };
    };
    const isSized = ({ width, height }) => Math.min(width, height) >= LEAST_PART;
    const isOnScreen = ({ left, top, width, height }) =>
      left < innerWidth && left + width > 0 && top < innerHeight && top + height > 0;
    // Before its styles are there, the page stands as no person sees it.
    const isStyled = () =>
      [...document.querySelectorAll("link[rel~=stylesheet]")].every(
        (link) => link.sheet || link.disabled || !matchMedia(link.media || "all").matches,
      );
    /** What an animation moves by its place is on its way, and that motion is a fault of its own. */
    const onTheWay = () =>
      document
        .getAnimations()
        .filter(({ effect }) =>
          effect
            ?.getKeyframes()
            .some((frame) =>
              Object.keys(frame).some((name) =>
                /^(top|right|bottom|left|inset|margin)/u.test(name),
              ),
            ),
        )
        .map(({ effect }) => effect.target);
    /** Keeps where each part of the first screen stands now. */
    kept.view = () => {
      if (window !== window.top || views.length >= MOST_LOOKS || !document.body || !isStyled())
        return;
      const parts = new Map();
      const moving = onTheWay();
      for (const element of [...document.body.querySelectorAll("*")].slice(0, MOST_PARTS)) {
        if (
          !(element instanceof HTMLElement) ||
          !isShown(element) ||
          moving.some((one) => one?.contains(element))
        )
          continue;
        const place = placeOf(element);
        if (isSized(place) && isOnScreen(place)) parts.set(element, place);
      }
      const waits = [...document.images]
        .filter((image) => !image.complete)
        .map((image) => [image, image.offsetHeight]);
      views.push({
        parts,
        waits,
        width: innerWidth,
        isFontLate: document.fonts.status === "loading",
      });
    };
    // Both edges must move, because a part that only grows stays where it is.
    const both = (one, other) =>
      Math.sign(one) === Math.sign(other)
        ? Math.sign(one) * Math.min(Math.abs(one), Math.abs(other))
        : 0;
    const moveOf = (was, now) => [
      both(now.left - was.left, now.left + now.width - was.left - was.width),
      both(now.top - was.top, now.top + now.height - was.top - was.height),
    ];
    const isSame = (one, other) => one && one.every((far, at) => Math.abs(far - other[at]) <= 1);
    const PICTURES = "img, video, canvas, svg";
    /** Words that flow with their line, what goes with the scroll, and an empty mark that lies on others have no place of their own. */
    const hasPlace = (element) => {
      const { display, position } = getComputedStyle(element);
      const isEmpty =
        !element.textContent.trim() &&
        !element.matches(PICTURES) &&
        !element.querySelector(PICTURES);
      if (isEmpty && ["absolute", "fixed"].includes(position)) return false;
      return (
        position !== "sticky" && (display !== "inline" || element.matches("img, video, canvas"))
      );
    };
    /** The slides of a carousel move sideways inside a box that is too small for them, in and out of its view. */
    const isSlide = (element, places) => {
      for (let at = element.parentElement; at && at !== document.body; at = at.parentElement) {
        if (getComputedStyle(at).overflowX === "visible") continue;
        const { left, width } = placeOf(at);
        const isOutside = (place) =>
          place.left + place.width <= left + 1 || place.left >= left + width - 1;
        if (at.scrollWidth > at.clientWidth + 1 || places.some(isOutside)) return true;
      }
      return false;
    };
    /** Each part that stood elsewhere on the first screen, without what only goes along with one. */
    kept.jumps = () => {
      const found = [];
      const moving = onTheWay();
      for (const { parts, waits, width, isFontLate } of kept.isTouched ? [] : views) {
        if (width !== innerWidth) continue;
        // A picture that takes its room late is a fault of its own.
        const isPictureLate = waits.some(
          ([image, height]) => Math.abs(image.offsetHeight - height) > 1,
        );
        const moves = new Map();
        for (const [element, was] of parts) {
          if (
            !element.isConnected ||
            !isShown(element) ||
            moving.some((one) => one?.contains(element))
          )
            continue;
          const now = placeOf(element);
          const [across, down] = moveOf(was, now);
          const [near, far] = [Math.abs(across), Math.abs(down)].sort((one, other) => one - other);
          const isParked = now.left + now.width <= 0 || now.top + now.height <= 0;
          if (!isSized(now) || isParked || far < LEAST_MOVE || (isPictureLate && down !== 0))
            continue;
          if (isFontLate && (far < FONT_MOVE || near > 3)) continue;
          moves.set(element, { move: [across, down], was, now, far: Math.round(far) });
        }
        for (const [element, one] of moves) {
          if (
            isSame(moves.get(element.parentElement)?.move, one.move) ||
            found.some((other) => isSame(other.move, one.move))
          )
            continue;
          if (hasPlace(element) && !(one.move[0] !== 0 && isSlide(element, [one.was, one.now])))
            found.push({ element, ...one });
        }
      }
      return found;
    };
    // A script that waits for the end of the page has not run yet, and a style can come after that.
    document.addEventListener(
      "readystatechange",
      () => document.readyState === "interactive" && kept.view(),
    );
    document.addEventListener(
      "load",
      (event) =>
        event.target?.nodeName === "LINK" && document.readyState === "interactive" && kept.view(),
      { capture: true },
    );
    addEventListener("load", () => kept.view());
  })();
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
      apply: (target, own, values) => after(Reflect.apply(target, own, values), own),
    });
  };
  // An animation of a script tells no event, so each is read when it is made or played.
  const readIntro = (animation) => {
    try {
      kept.intro([animation]);
    } catch {
      // What the audit cannot read must not change the page.
    }
  };
  wrap(Element.prototype, "animate", (animation) => {
    readIntro(animation);
    return animation;
  });
  wrap(window.Animation?.prototype, "play", (done, animation) => {
    readIntro(animation);
    return done;
  });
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
  // The views of a page while its data does not come, or fails.
  const [view, at] = VIEW;
  if (view !== "" && location.pathname === at) {
    const fails = view !== "data-waits";
    const later = window.setTimeout.bind(window);
    window.fetch = () => {
      kept.tried();
      if (!fails) return new Promise(() => {});
      kept.fail();
      return Promise.reject(new TypeError("Failed to fetch"));
    };
    const open = XMLHttpRequest.prototype.open;
    XMLHttpRequest.prototype.open = function (...values) {
      delete this.readyState;
      return Reflect.apply(open, this, values);
    };
    XMLHttpRequest.prototype.send = function () {
      kept.tried();
      if (!fails) return;
      later(() => {
        kept.fail();
        Object.defineProperty(this, "readyState", {
          value: XMLHttpRequest.DONE,
          configurable: true,
        });
        this.dispatchEvent(new Event("readystatechange"));
        for (const name of ["error", "loadend"]) this.dispatchEvent(new ProgressEvent(name));
      });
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
    if (typeof value !== "object" || value === null)
      return typeof value === "string" ? JSON.stringify(cut(value)) : String(value);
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
  const isPlain = (value) =>
    typeof value === "object" && value !== null && !(value instanceof Error);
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
      if (["click", "mousedown", "pointerdown"].includes(values[0])) {
        if (owner instanceof Element) kept.clicked.add(owner);
        else kept.isClicked = true;
      }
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
  // The browser tool never hears the end of the request for the script of a worker.
  for (const name of ["Worker", "SharedWorker"]) {
    if (!window[name]) continue;
    window[name] = new Proxy(window[name], {
      construct(target, values, made) {
        kept.workers.push(new URL(values[0], document.baseURI).href);
        return Reflect.construct(target, values, made);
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
// A page timer runs only for the first second of its chain and a frame for five, so the audit and its parts read one
// moment. The page reads a time that only its timers and frames move, so motion that a script draws stops at one place.
(() => {
  const HORIZON = 1000;
  const LAST_FRAME = 5000;
  const FRAME = 16;
  // After the first second, one frame of the browser draws this many frames of the page.
  const AT_ONCE = 8;
  // A task that reads the time for longer than this sees it pass, so a loop that waits for it ends.
  const BUSY = 50;
  // The time runs on by itself when no timer and no frame has run for this long, because a chain of answers can wait for it.
  const STILL = 300;
  // A person sees the page as it stands before a timer that waits this long.
  const SEEN = 100;
  // A time of 0 reads as no time to many scripts.
  const START = 100;
  // A held timer with a longer wait brings no content of the page.
  const TOLD = 10000;
  // Data libraries ask again after 1, 2 and 4 seconds before they give up.
  const [SHORT, GAP, SOON, MOST_WAIT] = [100, 4500, 300, 15000];
  const kept = window[Symbol.for("hard-eng")];
  const {
    setTimeout: real,
    requestAnimationFrame: realFrame,
    cancelAnimationFrame: stopFrame,
  } = window;
  const realNow = performance.now.bind(performance);
  // The scripts of the browser tool have no address, so their timers and their time are left alone.
  const isOfPage = (stack = new Error().stack) => stack.includes(`${location.protocol}//`);

  // A page that a script of a freed page opens stays free. One that this program opens does not.
  const WORD = "hard-eng-free";
  const opened = performance.getEntriesByType("navigation")[0]?.type;
  let isFree = false;
  try {
    isFree =
      (opened === "reload" || document.referrer !== "") && sessionStorage.getItem(WORD) !== null;
    if (!isFree) sessionStorage.removeItem(WORD);
  } catch {
    // An empty page has no storage.
  }

  /** The latest time of a timer or frame that has run. */
  let clock = 0;
  /** The time and the age of the chain of the running one. */
  let current = null;
  let age = 0;
  let read = START;
  let since = null;
  /** When the last timer or frame ran, or the time last ran on by itself. */
  let moved = null;
  const now = () => {
    moved ??= realNow();
    const still = realNow() - moved - STILL;
    if (current === null && still > 0) {
      clock = Math.max(clock, read - START) + still;
      moved += still;
    }
    if (since === null) {
      since = realNow();
      real.call(window, () => {
        since = null;
      });
    }
    read = Math.max(read, START + (current ?? clock));
    const busy = realNow() - since;
    return busy > BUSY ? read + busy : read;
  };
  const caller = () => new Error().stack.split("\n")[3] ?? "";
  performance.now = () => (isOfPage(caller()) ? now() : realNow());
  // Some motion libraries read the date and not the time of the page.
  const realDate = Date.now;
  Date.now = () => (isOfPage(caller()) ? Math.floor(performance.timeOrigin + now()) : realDate());

  // Each timer and frame of the page by the id that the page holds, and those that are held back.
  const timers = new Map();
  const frames = new Map();
  const later = new Set();
  /** The timers that the page set after a request failed, which can ask again. */
  const asked = new Set();
  let hasFailed = false;
  let lastTry = null;

  const run = (job, callback, values) => {
    const was = [age, current];
    [age, current] = [job.age, job.when];
    clock = Math.max(clock, job.when);
    since = null;
    moved = realNow();
    try {
      callback(...values);
    } finally {
      [age, current] = was;
    }
  };
  /** Work that runs together with other work, so a fault of one does not stop the next. */
  const alone = (work) => {
    try {
      work();
    } catch (why) {
      reportError(why);
    }
  };

  const tick = (id) => {
    const job = timers.get(id);
    if (!job) return;
    if (job.age > HORIZON && !isFree && !job.isAsked) {
      if (job.isOnce) later.add(id);
      return;
    }
    if (job.isOnce && job.step >= SEEN) kept.view();
    const now = { age: job.age, when: job.when };
    if (job.isOnce) {
      timers.delete(id);
      asked.delete(id);
    } else {
      job.age += job.step;
      job.when += job.step;
    }
    run(now, job.callback, job.values);
  };
  for (const name of ["setTimeout", "setInterval"]) {
    const start = window[name];
    window[name] = (callback, delay, ...values) => {
      if (typeof callback !== "function" || !isOfPage())
        return start.call(window, callback, delay, ...values);
      const step = Math.max(Number(delay) || 0, 1);
      const job = { callback, values, step, isOnce: name === "setTimeout", isAsked: hasFailed };
      job.age = age + step;
      job.when = (current ?? clock) + step;
      let id = null;
      job.arm = () => {
        job.real = start.call(window, () => tick(id), delay);
      };
      job.arm();
      id = job.real;
      timers.set(id, job);
      if (hasFailed && step >= SHORT) {
        kept.mayAskAgain = true;
        asked.add(id);
      }
      return id;
    };
  }
  const forget = (id) => {
    later.delete(id);
    asked.delete(id);
  };
  for (const name of ["clearTimeout", "clearInterval"]) {
    const stop = window[name];
    window[name] = (id) => {
      const job = timers.get(id);
      timers.delete(id);
      forget(id);
      stop.call(window, job ? job.real : id);
    };
  }

  // The frames of the page have ids of their own, apart from those of the timers and of the browser tool.
  let lastFrame = 1e9;
  const batch = new Set();
  let drawing = 0;
  const fire = (id) => {
    const job = frames.get(id);
    if (!job) return;
    frames.delete(id);
    run(job, job.callback, [START + job.when]);
  };
  const draw = () => {
    drawing = 0;
    for (let at = 0; at < AT_ONCE && batch.size > 0; at += 1) {
      const ids = [...batch];
      batch.clear();
      for (const id of ids) alone(() => fire(id));
    }
    if (batch.size > 0) drawing = realFrame.call(window, draw);
  };
  const arm = (id, job) => {
    job.real = 0;
    if (job.age <= HORIZON) job.real = realFrame.call(window, () => fire(id));
    else if (job.age <= LAST_FRAME || isFree) {
      batch.add(id);
      drawing ||= realFrame.call(window, draw);
    } else later.add(id);
  };
  window.requestAnimationFrame = (callback) => {
    if (!isOfPage()) return realFrame.call(window, callback);
    lastFrame += 1;
    const job = { callback, age: age + FRAME, when: (current ?? clock) + FRAME };
    frames.set(lastFrame, job);
    arm(lastFrame, job);
    return lastFrame;
  };
  window.cancelAnimationFrame = (id) => {
    const job = frames.get(id);
    if (!job) {
      stopFrame.call(window, id);
      return;
    }
    frames.delete(id);
    batch.delete(id);
    forget(id);
    if (job.real) stopFrame.call(window, job.real);
  };

  /** Runs one held timer or frame now. */
  const release = (id) => {
    if (!later.delete(id)) return;
    const frame = frames.get(id);
    if (frame) return arm(id, frame);
    const job = timers.get(id);
    timers.delete(id);
    asked.delete(id);
    alone(() => run(job, job.callback, job.values));
  };
  /** A step of a person gives each chain that has stopped another second. */
  const renew = () => {
    for (const [id, job] of timers) {
      if (job.step > HORIZON || job.age <= HORIZON) continue;
      job.age = job.step;
      job.when = clock + job.step;
      if (later.delete(id)) job.arm();
    }
    for (const [id, job] of frames) {
      if (!later.delete(id)) continue;
      job.age = FRAME;
      job.when = clock + FRAME;
      arm(id, job);
    }
  };
  for (const name of ["pointerdown", "pointermove", "keydown", "input"]) {
    addEventListener(
      name,
      (event) => {
        if (!event.isTrusted) return;
        // A browser with no window tells by itself of a pointer that stands on the page.
        if (name !== "pointermove") kept.isTouched = true;
        renew();
      },
      { capture: true },
    );
  }
  // A page can wait with a timer for a script that is late.
  // The load of a script goes to the document and not to the window.
  document.addEventListener("load", (event) => event.target?.nodeName === "SCRIPT" && renew(), {
    capture: true,
  });

  const isPending = () =>
    frames.size > [...later].filter((id) => frames.has(id)).length ||
    [...timers].some(([id, job]) => !later.has(id) && job.age <= HORIZON);
  const pause = (time) => new Promise((done) => real.call(window, done, time));
  /** Ends when no chain still runs, and tells whether one is held. */
  /** Before a step, `isStep` ends the look for jumps: what a person moves is none. */
  kept.ready = async (isStep = false) => {
    if (isStep) kept.isTouched = true;
    for (let left = 1000; left > 0 && isPending(); left -= 1) await pause(10);
    return later.size > 0 || kept.late() ? "held" : "ready";
  };
  // A timer past the first second is held when it comes, so it is told also before then.
  const isLate = (job) => job.isOnce && !job.isAsked && job.age > HORIZON && job.step <= TOLD;
  kept.late = () => [...timers.values()].some(isLate);
  /** The longest delay of the timers that still run one time, or 0. */
  kept.timer = () =>
    Math.max(
      0,
      ...[...timers.values()]
        .filter((job) => job.isOnce && job.step <= TOLD)
        .map((job) => job.step),
    );
  /** Runs each timer once that is held or would be when it comes. What it sets stays held. */
  kept.flush = () => {
    const late = [...timers].filter(([id, job]) => later.has(id) || isLate(job));
    for (const [id] of late) {
      later.add(id);
      release(id);
    }
  };
  kept.freeTimers = () => {
    isFree = true;
    try {
      sessionStorage.setItem(WORD, "");
    } catch {
      // An empty page has no storage.
    }
    for (const id of [...later]) release(id);
  };
  kept.timersDone = () => {
    isFree = false;
    return kept.ready();
  };
  kept.fail = () => {
    hasFailed = true;
  };
  kept.tried = () => {
    lastTry = realNow();
  };
  /** Ends when the page has made its last try to get its data. */
  kept.quiet = async () => {
    const last = realNow() + MOST_WAIT;
    while (realNow() < Math.min(last, (lastTry ?? -GAP) + (asked.size > 0 ? GAP : SOON)))
      await pause(SHORT);
    return "quiet";
  };
  // The listeners above are none of the page.
  kept.isClicked = false;
})();
