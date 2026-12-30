(async (asked) => {
  const kept = window.hardEngFlow?.seen ?? {};
  const names = window[Symbol.for("hard-eng")]?.names ?? new Map();
  const HEADINGS = "h1, h2, h3, [role=heading]";
  const CONTROLS = "a[href], button, input:not([type=hidden]), select, textarea, [role=button]";
  const MEDIA = "svg, img, canvas, video, picture, progress";
  const BARS = "header, footer, nav, aside, [role=tablist]";
  const POPUPS = "dialog[open], [role=dialog], [role=menu], [popover]:popover-open";
  const MOVES = ["transform", "translate", "scale", "rotate"];
  const above = (element) => element.parentElement ?? element.getRootNode().host ?? null;
  const clean = (text) => text.replace(/\s+/g, " ").trim();
  const all = () => [
    ...(document.body ? [document.body, ...document.body.querySelectorAll("*")] : []),
  ];
  /** Each element below, also in shadow trees. */
  const deep = (root) => {
    const found = [
      ...(root.shadowRoot?.querySelectorAll("*") ?? []),
      ...root.querySelectorAll("*"),
    ];
    for (const element of found)
      if (element.shadowRoot) found.push(...element.shadowRoot.querySelectorAll("*"));
    return found;
  };
  const box = (element) => element.getBoundingClientRect();
  const isShown = (element) => {
    const rect = box(element);
    return (
      element.checkVisibility({ visibilityProperty: true, opacityProperty: true }) &&
      rect.width > 0 &&
      rect.height > 0
    );
  };
  const isClear = (colour) =>
    colour === "transparent" || /(^rgba\([^)]*,\s*0|\/\s*0%?)\)$/.test(colour);
  const behind = (element) => {
    for (let at = above(element); at; at = above(at)) {
      const colour = getComputedStyle(at).backgroundColor;
      if (!isClear(colour)) return colour;
    }
    return "rgb(255, 255, 255)";
  };
  const isFilled = (element, style) =>
    style.backgroundImage !== "none" ||
    (!isClear(style.backgroundColor) && style.backgroundColor !== behind(element));
  const hasBorder = (style) =>
    ["Top", "Right", "Bottom", "Left"].some(
      (side) =>
        parseFloat(style[`border${side}Width`]) >= 1 && !isClear(style[`border${side}Color`]),
    );

  /** True when a person can read a word at this place: not cut off by a box above it, and on the page. */
  const isOnScreen = (rect, element) => {
    const x = rect.left + rect.width / 2;
    const y = rect.top + rect.height / 2;
    if (rect.width < 0.5 || rect.height < 0.5 || x < 0 || x > innerWidth || y + scrollY < 0)
      return false;
    for (
      let at = element;
      at && at !== document.body && at !== document.documentElement;
      at = above(at)
    ) {
      const style = getComputedStyle(at);
      if (style.clipPath !== "none") return false;
      if (style.overflowX === "visible" || style.display === "inline") continue;
      const holder = box(at);
      if (x < holder.left || x > holder.right || y < holder.top || y > holder.bottom) return false;
    }
    return true;
  };
  const isReadable = (element) => {
    const style = getComputedStyle(element);
    return (
      element.checkVisibility({ visibilityProperty: true, opacityProperty: true }) &&
      !element.closest("[aria-hidden=true], script, style, noscript") &&
      !isClear(style.webkitTextFillColor)
    );
  };
  const words = (outer) => {
    if (!outer) return [];
    const found = [];
    const walker = document.createTreeWalker(outer, NodeFilter.SHOW_TEXT);
    while (walker.nextNode()) {
      const node = walker.currentNode;
      if (!node.data.trim() || !isReadable(node.parentElement)) continue;
      for (const match of node.data.matchAll(/\S+/g)) {
        const range = document.createRange();
        range.setStart(node, match.index);
        range.setEnd(node, match.index + match[0].length);
        if ([...range.getClientRects()].some((rect) => isOnScreen(rect, node.parentElement)))
          found.push(match[0]);
      }
    }
    return found;
  };
  const ownText = (element) =>
    [...element.childNodes].some((node) => node.nodeType === 3 && node.data.trim() !== "");
  const paintsPseudo = (element) =>
    ["::before", "::after"].some((pseudo) => {
      const style = getComputedStyle(element, pseudo);
      return (
        !["none", "normal"].includes(style.content) &&
        (isFilled(element, style) || hasBorder(style) || /[^"'\s]/.test(style.content))
      );
    });
  const paints = (element) => {
    if (!isShown(element)) return false;
    const style = getComputedStyle(element);
    if (element.matches(MEDIA) || paintsPseudo(element)) return true;
    if (ownText(element) && isReadable(element)) return true;
    return element !== document.body && (isFilled(element, style) || hasBorder(style));
  };
  const mainOf = () => document.querySelector("main, [role=main]") ?? document.body;
  const isBlank = (root) => {
    // A part below the first screen is read as far as its own first screen.
    const limit = Math.max(innerHeight, box(root).top + innerHeight);
    return (
      !(root !== document.body && root.isConnected && paintsOwn(root)) &&
      !deep(root).some((element) => box(element).top < limit && paints(element))
    );
  };
  const paintsOwn = (element) =>
    ownText(element) ||
    getComputedStyle(element).backgroundImage !== "none" ||
    paintsPseudo(element);

  /** A skeleton that a library draws: plain shapes, larger than an icon, with no text. */
  const isDrawnSkeleton = (element) =>
    element.localName === "svg" &&
    isShown(element) &&
    box(element).width >= 80 &&
    box(element).height >= 32 &&
    element.textContent.trim() === "" &&
    element.querySelectorAll("rect, circle").length >= 2 &&
    !element.querySelector("path, image, line, polyline, polygon");
  const isEmptyBone = (element) => {
    const rect = box(element);
    return (
      element !== document.body &&
      element.childElementCount === 0 &&
      element.textContent.trim() === "" &&
      !element.matches(`${MEDIA}, ${CONTROLS}, hr, br`) &&
      rect.width >= 40 &&
      rect.height >= 8 &&
      rect.height <= 200 &&
      isShown(element) &&
      isFilled(element, getComputedStyle(element))
    );
  };
  /** How many of each loading sign the page shows. */
  const loadingSigns = () => {
    const elements = document.body ? [document.body, ...deep(document.body)] : [];
    const signs = {};
    const count = (name, many) => {
      if (many > 0) signs[name] = (signs[name] ?? 0) + many;
    };
    const busy = "[aria-busy=true], [role=progressbar], progress:not([value])";
    count("busy", elements.filter((element) => element.matches(busy) && isShown(element)).length);
    count("spinning", endless().filter(isShown).length);
    count("drawn", elements.filter(isDrawnSkeleton).length);
    const bones = elements.filter(isEmptyBone).length;
    count("bones", bones >= 2 ? bones : 0);
    for (const [word] of words(document.body)
      .join(" ")
      .matchAll(/\bloading\b|please wait|…|\.\.\./gi)) {
      count(word.toLowerCase(), 1);
    }
    return signs;
  };
  const endless = () =>
    document
      .getAnimations()
      .filter((one) => one.effect?.target && one.effect.getComputedTiming().iterations === Infinity)
      .map((one) => one.effect.target);
  /** All that the page shows: its words and where its boxes are. The box of what moves without end is never the same. */
  const view = () => {
    const moved = endless();
    const boxes = all()
      .filter((element) => element !== document.body && paints(element))
      .map((element) => {
        if (moved.some((target) => target.contains(element))) return [element.localName];
        const rect = box(element);
        return [element.localName, ...[rect.x, rect.y, rect.width, rect.height].map(Math.round)];
      });
    return JSON.stringify([words(document.body), boxes]);
  };

  const found = [];
  const add = (place, rule, amount, way) => {
    if (place)
      found.push({ part: place.part, element: place.element, way: way ?? "body", rule, amount });
  };
  const way = (element) => {
    const steps = [];
    for (let at = element; at && at !== document.body; at = above(at)) {
      const siblings = [...(at.parentElement ?? at.getRootNode()).children];
      const tag = /^[a-z][a-z0-9-]{0,39}$/.test(at.localName) ? at.localName : "*";
      steps.unshift(`${tag}:nth-child(${siblings.indexOf(at) + 1})`);
    }
    return ["body", ...steps].join(" > ");
  };
  const blame = (element, rule, amount) => add(names.get(element), rule, amount, way(element));
  const screen = (rule, amount) => add({ part: "page", element: "screen" }, rule, amount);
  const answer = (more) => {
    const flow = window.hardEngFlow;
    const told = {
      found,
      signs: {},
      view: "",
      waiting: flow?.waiting() ?? 0,
      failures: flow?.failures() ?? 0,
    };
    return JSON.stringify({ ...told, ...more });
  };

  const controlsInSight = () =>
    all().filter(
      (element) => element.matches(CONTROLS) && isShown(element) && box(element).top < innerHeight,
    );

  const frameName = (element) => {
    const text = clean(element.textContent);
    return (
      text &&
      JSON.stringify([
        element.localName,
        element.getAttribute("aria-label"),
        element.getAttribute("role"),
        text,
      ])
    );
  };
  /** A header, menu or main content that the start threw away and drew again. */
  const judgeRebuilt = () => {
    for (const old of window.hardEngFlow.framed()) {
      const name = !old.isConnected && frameName(old);
      const now =
        name &&
        [...document.querySelectorAll(old.localName)].find(
          (other) => isShown(other) && frameName(other) === name,
        );
      if (now) blame(now, "rebuiltAtStart", 1);
    }
  };
  const MAIN = "main, [role=main]";
  const isBare = (element) =>
    ["div", "span"].includes(element.localName) &&
    !element.hasAttribute("class") &&
    !element.hasAttribute("style");
  const WAITING = /\bloading\b|please wait|…|\.\.\./i;
  /** The words of the sent main content as they show before any script runs. */
  const sentWords = async (html) => {
    const frame = document.createElement("iframe");
    frame.sandbox = "allow-same-origin";
    frame.style.cssText = `position:absolute;left:-10000px;top:0;border:0;width:${innerWidth}px;height:${innerHeight}px`;
    const loaded = new Promise((done) => {
      frame.onload = done;
      setTimeout(done, 2000);
    });
    frame.srcdoc = html;
    document.documentElement.append(frame);
    await loaded;
    const main = frame.contentDocument?.querySelector(MAIN);
    // The frame runs no script, so it would show what only such a browser shows.
    for (const element of main?.querySelectorAll("noscript") ?? []) element.remove();
    const text = main ? clean(main.innerText) : "";
    frame.remove();
    return text;
  };
  /** The words of each part that is folded away and that a person can open. */
  const foldedWords = () =>
    [...mainOf().querySelectorAll("[role=tabpanel], details, [id]")]
      .filter(
        (part) =>
          part.matches("[role=tabpanel], details") ||
          document.querySelector(`[aria-controls~="${CSS.escape(part.id)}"]`),
      )
      .flatMap((part) => {
        const walker = document.createTreeWalker(part, NodeFilter.SHOW_TEXT);
        const texts = [];
        while (walker.nextNode()) texts.push(walker.currentNode.data);
        return texts;
      });
  /** The sent page against the view while the data is held. */
  const judgeSent = async (hasSign) => {
    const html = await window.hardEngFlow.sent();
    const main = new DOMParser().parseFromString(html, "text/html").querySelector(MAIN);
    if (!main) return;
    if (!main.textContent.trim() && [...main.querySelectorAll("*")].every(isBare)) {
      if (!isBlank(mainOf())) screen("sentEmpty", 1);
      return;
    }
    if (!hasSign) return;
    const text = await sentWords(html);
    const words = text.split(" ").filter(Boolean);
    const now = new Set(clean([mainOf().innerText, ...foldedWords()].join(" ")).split(" "));
    const gone = words.filter((word) => !now.has(word));
    if (words.length >= 4 && !WAITING.test(text) && gone.length * 2 > words.length)
      screen("stepBack", 1);
  };

  const state = window[Symbol.for("hard-eng")];
  const held = async () => {
    state.view();
    kept.href = location.href;
    kept.headings = all()
      .filter((element) => element.matches(HEADINGS) && isShown(element))
      .map((element) => [element, words(element).join(" ")]);
    kept.controls = new Set(controlsInSight());
    kept.all = new Set(all());
    kept.scroll = [scrollX, scrollY];
    kept.painted = all()
      .filter((element) => element !== document.body && paints(element))
      .map((element) => [element, box(element)]);
    for (const element of all()) {
      if (!element.matches("[aria-busy=true]") || !isShown(element)) continue;
      const rect = box(element);
      const isEmpty =
        !paintsOwn(element) && !isFilled(element, getComputedStyle(element)) && isBlank(element);
      if (rect.width >= 40 && rect.height >= 40 && isEmpty)
        blame(element, "blankBusy", Math.round(rect.height));
    }
    if (isBlank(mainOf())) screen("blankLoading", 1);
    const told = { signs: loadingSigns(), view: view() };
    judgeRebuilt();
    const hasSign = Object.keys(told.signs).length > 0;
    if (!kept.isSentRead) await judgeSent(hasSign).catch(() => screen("sentUnread", 1));
    kept.isSentRead = true;
    return answer(told);
  };

  const isRepeated = (control) => {
    for (let at = above(control); at && at !== document.body; at = above(at)) {
      const isLike = (other) =>
        other !== at &&
        other.localName === at.localName &&
        other.className === at.className &&
        other.querySelector(CONTROLS);
      if (
        at.matches("li, tr, article, [role=row], [role=listitem]") ||
        [...above(at).children].some(isLike)
      )
        return true;
    }
    return false;
  };
  /** How far a point may be off and still stand where it stood. */
  const STILL = 4;
  const spot = (element) => {
    const rect = box(element);
    return [rect.x + scrollX, rect.y + scrollY];
  };
  const apart = (one, other) =>
    Math.round(Math.max(Math.abs(one[0] - other[0]), Math.abs(one[1] - other[1])));
  /** The control, with each box that came only to hold it. */
  const newBranch = (control) => {
    let at = control;
    while (
      above(at) &&
      !kept.all.has(above(at)) &&
      above(at).textContent.trim() === control.textContent.trim()
    )
      at = above(at);
    return at;
  };
  /** What stood there while the data loaded and is pushed or covered because the control came. */
  const judgeLate = (control) => {
    const branch = newBranch(control);
    const stood = kept.painted.filter(
      ([element]) =>
        element.isConnected &&
        isShown(element) &&
        !element.contains(branch) &&
        !branch.contains(element),
    );
    const now = stood.map(([element]) => spot(element));
    const was = branch.style.getPropertyValue("display");
    const priority = branch.style.getPropertyPriority("display");
    branch.style.setProperty("display", "none", "important");
    const without = stood.map(([element]) => spot(element));
    branch.style.setProperty("display", was, priority);
    let moved = null;
    stood.forEach(([element, old], at) => {
      const before = [old.x + kept.scroll[0], old.y + kept.scroll[1]];
      const far = apart(now[at], before);
      if (far > STILL && apart(without[at], before) <= STILL && far > (moved?.far ?? 0))
        moved = { element, far };
    });
    if (moved) return blame(moved.element, "lateControl", moved.far);
    for (const [element] of stood) {
      if (!element.matches(CONTROLS) && !ownText(element)) continue;
      const rect = box(element);
      const top = document.elementFromPoint(rect.x + rect.width / 2, rect.y + rect.height / 2);
      if (top && (top === control || control.contains(top)))
        return blame(element, "lateControl", 1);
    }
  };
  const after = () => {
    judgeRebuilt();
    for (const [element, before] of kept.headings ?? []) {
      if (!element.isConnected || !isShown(element)) continue;
      const now = words(element).join(" ");
      if (before && now && now !== before) blame(element, "changedHeading", 1);
    }
    if (location.href === kept.href) {
      for (const control of controlsInSight()) {
        if (!kept.controls.has(control) && !isRepeated(control)) judgeLate(control);
      }
    }
    for (const one of state.jumps()) {
      if (names.has(one.element))
        add(names.get(one.element), "openJump", one.far, state.wayOfJump(one));
    }
    return answer({ signs: loadingSigns(), view: view() });
  };

  const viewKey = () =>
    JSON.stringify([
      location.href,
      [...document.querySelectorAll("[role=tab][aria-selected=true]")].map((tab) =>
        clean(tab.textContent),
      ),
    ]);
  const regions = () => {
    const panels = [...document.querySelectorAll("[role=tabpanel]")].filter(isShown);
    return panels.length ? panels : [mainOf()];
  };
  const barName = (bar) =>
    JSON.stringify([
      bar.localName,
      bar.getAttribute("aria-label"),
      bar.getAttribute("role"),
      words(bar),
    ]);
  const shownRegions = () => regions().map((region) => ({ region, count: words(region).length }));
  const movement = (element) =>
    element
      .getAnimations({ subtree: true })
      .some((one) =>
        one.effect
          .getKeyframes()
          .some((frame) => ["opacity", ...MOVES].some((name) => name in frame)),
      );
  const look = (element) => {
    const style = getComputedStyle(element);
    return `${style.opacity} ${style.transform} ${style.translate} ${style.scale} ${JSON.stringify(box(element))}`;
  };
  /** The popup, the box around it, and each box further out that the step added to hold it. */
  const arrived = (popup, stood) => {
    const all = [popup, above(popup)];
    for (let at = above(all[1]); at && at !== document.body && !stood.has(at); at = above(at))
      all.push(at);
    return all;
  };
  /** Reads each new popup. It also runs on the change that shows one, where its motion has not yet ended. */
  const notice = (state) => {
    for (const popup of document.querySelectorAll(POPUPS)) {
      if (state.open.has(popup) || !isShown(popup) || popup.matches("[role=alert]")) continue;
      const layers = arrived(popup, state.stood);
      const seen = state.popups.get(popup);
      if (!seen)
        state.popups.set(popup, {
          first: layers.map(look).join(),
          moves: layers.some(movement),
          frames: 0,
        });
      else if (seen.frames < 6) {
        seen.frames += 1;
        seen.moves ||= layers.map(look).join() !== seen.first || movement(popup);
      }
    }
  };
  const watch = () => {
    const state = kept.watch;
    if (!state || state.isOver) return;
    if (state.hadContent && isBlank(mainOf())) state.wasBlank = true;
    notice(state);
    listen(state);
    notePale(state);
    noteFade(state);
    noteGone(state);
    requestAnimationFrame(watch);
  };

  const hitAt = (element) => {
    const rect = box(element);
    return document.elementFromPoint(rect.x + rect.width / 2, rect.y + rect.height / 2);
  };
  const menuLinks = () =>
    [...document.querySelectorAll("nav a[href], header a[href]")].filter(
      (link) => isShown(link) && !link.closest("main, [role=main], [role=tablist], [role=tab]"),
    );
  /** What a person changes the view with. An app without addresses has buttons there. */
  const ENTRY = "a[href], button, [role=button], [role=tab]";
  // One button in a header is no menu.
  const isEntry = (element) =>
    element.closest(`nav, [role=tablist]${element.matches("a[href]") ? ", header" : ""}`) !==
      null && element.closest("main, [role=main]") === null;
  const menuEntries = () =>
    [...document.querySelectorAll(ENTRY)].filter((entry) => isEntry(entry) && isShown(entry));
  const isInSight = (rect) =>
    rect.right > 0 && rect.left < innerWidth && rect.bottom > 0 && rect.top < innerHeight;
  const isPinned = (element) => {
    for (let at = element; at; at = above(at))
      if (["fixed", "sticky"].includes(getComputedStyle(at).position)) return true;
    return false;
  };
  /** A bar under the content goes where the content ends. */
  const isUnder = (bar) =>
    !isPinned(bar) &&
    (bar.closest("footer, [role=contentinfo]") !== null ||
      box(bar).top >= box(mainOf()).bottom - 1);
  const bars = () => [...document.querySelectorAll("header, nav")];
  /** Each header and menu outside the content that is on screen, where it stands, and where it stood before the scroll. */
  const tops = (rested) =>
    bars()
      .filter(
        (bar) =>
          isShown(bar) && !bar.closest("main, [role=main]") && isInSight(box(bar)) && !isUnder(bar),
      )
      .map((bar) => {
        const [was, scroll, name] = [box(bar), [scrollX, scrollY], barName(bar)];
        return {
          bar,
          name,
          place: names.get(bar),
          path: way(bar),
          was,
          scroll,
          rest: rested.get(bar) ?? was,
        };
      });
  const pageAt = () => location.pathname + (location.hash.startsWith("#/") ? location.hash : "");
  /** Whether the page has a scroll bar that takes room, or null when no scroll bar can change its width. */
  const scrollBar = () => {
    const root = getComputedStyle(document.documentElement);
    const overflow =
      root.overflowY === "visible" ? getComputedStyle(document.body).overflowY : root.overflowY;
    if (["hidden", "clip", "scroll"].includes(overflow)) return null;
    if (root.scrollbarGutter.includes("stable") || root.scrollbarWidth === "none") return null;
    return document.documentElement.scrollHeight > innerHeight;
  };
  const frames = async (count) => {
    for (let frame = 0; frame < count; frame += 1)
      await new Promise((next) => requestAnimationFrame(next));
  };
  /** A person taps a menu that stays on screen from far down a page too. */
  const scrollAway = async (link) => {
    const was = scrollY;
    scrollTo(scrollX, Math.min(600, document.documentElement.scrollHeight - innerHeight));
    await frames(3);
    if (scrollY > 4 && link.contains(hitAt(link))) return true;
    scrollTo(scrollX, was);
    return false;
  };
  /** A view change that takes the whole page as its picture gives each tap to the root. */
  const listen = (state) => {
    const ends = document
      .getAnimations()
      .filter((one) => one.effect?.pseudoElement?.startsWith("::view-transition"))
      .map((one) => one.effect.getComputedTiming().endTime);
    const longest = Math.round(Math.max(0, ...ends));
    if (longest >= 120 && menuEntries().some((one) => hitAt(one) === document.documentElement)) {
      state.deaf = Math.max(state.deaf ?? 0, longest);
    }
  };

  const LISTS = "ul, ol, tbody, [role=list], [role=listbox], [role=grid], [role=rowgroup]";
  /** The element that a step names, in the forms of the browser tool that a page script can read. */
  const named = (selector) => {
    if (!selector) return null;
    if (selector.startsWith("xpath=")) {
      return document.evaluate(
        selector.slice(6),
        document,
        null,
        XPathResult.FIRST_ORDERED_NODE_TYPE,
        null,
      ).singleNodeValue;
    }
    if (selector.startsWith("text=")) {
      const text = clean(selector.slice(5));
      const hasText = (element) =>
        [...element.childNodes].some((node) => node.nodeType === 3 && clean(node.data) === text);
      return all().find((element) => isShown(element) && hasText(element)) ?? null;
    }
    try {
      return document.querySelector(selector);
    } catch {
      return null;
    }
  };
  /** How high the lists are that stand over the element. */
  const listedAbove = (element) => {
    const own = box(element);
    return [...document.querySelectorAll(LISTS)]
      .filter(
        (list) =>
          list.compareDocumentPosition(element) & Node.DOCUMENT_POSITION_FOLLOWING &&
          !list.contains(element),
      )
      .map(box)
      .filter((list) => list.left < own.right && list.right > own.left)
      .reduce((sum, list) => sum + list.height, 0);
  };
  const inner = (element) => clean(element.innerText ?? "");
  const rowsOf = () =>
    [...document.querySelectorAll(LISTS)]
      .filter((list) => mainOf().contains(list) && isShown(list) && !list.closest("nav, header"))
      .map((list) => ({
        place: names.get(list),
        path: way(list),
        rows: [...list.children].filter(isShown).map(inner).filter(Boolean),
      }))
      .filter((list) => list.rows.length >= 3);
  const marks = (element) =>
    new Set([
      ...element.classList,
      ...["aria-pressed", "aria-current", "aria-selected", "data-state"].map(
        (name) => `${name}=${element.getAttribute(name)}`,
      ),
    ]);
  /** A button among like buttons that may show one view at a time. */
  const toggleAt = (target) => {
    const button = target?.closest("button, [role=button]");
    if (!button || button.matches("[role=tab]") || button.closest("[role=tablist]")) return null;
    const group = [...button.parentElement.children].filter((one) =>
      one.matches("button, [role=button]"),
    );
    if (group.length < 2) return null;
    return {
      button,
      group: group.map((one) => [one, marks(one)]),
      url: location.href,
      text: inner(mainOf()),
      around: inner(button.parentElement),
    };
  };
  /** True when a mark went from one button of the group to the pressed one, and the content changed with it. */
  const isTabPress = ({ button, group, url, text, around }) => {
    if (!button.isConnected || location.href !== url || document.querySelector("[role=tabpanel]"))
      return false;
    const had = group.find(([one]) => one === button)[1];
    const got = [...marks(button)].filter((mark) => !had.has(mark));
    const isMoved = got.some((mark) =>
      group.some(
        ([other, was]) =>
          other !== button && other.isConnected && was.has(mark) && !marks(other).has(mark),
      ),
    );
    const rest = (all, own) => all.replace(own, "");
    return isMoved && rest(inner(mainOf()), inner(button.parentElement)) !== rest(text, around);
  };
  const seenArea = (element) => {
    const rect = box(element);
    const width = Math.min(rect.right, innerWidth) - Math.max(rect.left, 0);
    const height = Math.min(rect.bottom, innerHeight) - Math.max(rect.top, 0);
    return Math.max(width, 0) * Math.max(height, 0);
  };
  /** What began to move with the step. One that ended before it is still listed when it keeps its last frame. */
  const begun = (state) => document.getAnimations().filter((one) => !state.moving.has(one));
  /** A large part of the content that starts see-through and takes long to show. */
  const notePale = (state) => {
    for (const one of begun(state)) {
      const { target, pseudoElement } = one.effect ?? {};
      if (!target || pseudoElement || target.closest(`${POPUPS}, [role=alert], [role=status]`))
        continue;
      const main = mainOf();
      if (
        !(main.contains(target) || target.contains(main)) ||
        seenArea(target) < 0.3 * seenArea(main)
      )
        continue;
      const { delay, duration, iterations } = one.effect.getComputedTiming();
      const pale = Math.round(delay + 0.7 * duration);
      if (
        iterations === 1 &&
        pale > 200 &&
        parseFloat(one.effect.getKeyframes()[0]?.opacity) <= 0.3
      ) {
        state.entrance = { element: target, pale };
      }
    }
  };
  /** A menu that stands fades too when the animated box holds all of the page. */
  const noteFade = (state) => {
    if (state.fade) return;
    for (const { effect } of begun(state)) {
      const { target, pseudoElement } = effect ?? {};
      if (!target || pseudoElement || target.closest(POPUPS)) continue;
      const { endTime } = effect.getComputedTiming();
      if (
        endTime >= 100 &&
        endTime < Infinity &&
        seenArea(target) >= 0.9 * innerWidth * innerHeight &&
        parseFloat(effect.getKeyframes()[0]?.opacity) <= 0.3 &&
        kept.bars.some(([old, name]) =>
          [...target.querySelectorAll(old.localName)].some(
            (bar) =>
              (bar === old || (!old.isConnected && barName(bar) === name)) &&
              bar.querySelector(ENTRY),
          ),
        )
      )
        state.fade = { element: target, time: Math.round(endTime) };
    }
  };
  /** Read only after a change, because the words of a long list take long to read. */
  const noteGone = (state) => {
    if (!state.isChanged || !state.lists.length) return;
    state.isChanged = false;
    const text = inner(mainOf());
    for (const list of state.lists) list.isGone ||= list.rows.every((row) => !text.includes(row));
  };

  const before = async () => {
    kept.views ??= new Map();
    const key = viewKey();
    if (!kept.views.has(key)) kept.views.set(key, shownRegions());
    kept.bars = [...document.querySelectorAll(BARS)]
      .filter(isShown)
      .map((bar) => [bar, barName(bar), names.get(bar), way(bar)]);
    const target = named(asked.target);
    const link = menuLinks().find((one) => one.contains(target));
    const rested = new Map(bars().map((bar) => [bar, box(bar)]));
    if (!(link && (await scrollAway(link)))) target?.scrollIntoView({ block: "center" });
    kept.from = { key: viewKey(), page: pageAt(), link, tops: tops(rested), bar: scrollBar() };
    kept.target = target
      ? {
          element: target,
          top: box(target).top,
          above: listedAbove(target),
          scroll: scrollY,
          place: names.get(target),
          way: way(target),
          open: openAbove(target),
        }
      : null;
    kept.toggle = toggleAt(target);
    kept.switch = pressed.switchAt(target);
    kept.grounds = pressed.grounds();
    kept.mark = { time: performance.now() };
    kept.watch = {
      isOver: false,
      hadContent: !isBlank(mainOf()),
      wasBlank: false,
      open: new Set([...document.querySelectorAll(POPUPS)].filter(isShown)),
      popups: new Map(),
      stood: new Set(all()),
      moving: new Set(document.getAnimations()),
      lists: rowsOf(),
    };
    const state = kept.watch;
    state.observer = new MutationObserver(() => {
      state.isChanged = true;
      notice(state);
    });
    state.observer.observe(document, { subtree: true, childList: true, attributes: true });
    requestAnimationFrame(watch);
    return answer({});
  };
  const during = () => {
    kept.during = { key: viewKey(), counts: shownRegions().map((one) => one.count) };
    return answer({});
  };
  /** The times of the step, read before the measures of this program name the page again. */
  const timed = async () => {
    if (!kept.watch) return answer({});
    for (let frame = 0; frame < 8; frame += 1)
      await new Promise((next) => requestAnimationFrame(next));
    const end = performance.now();
    await new Promise((next) => setTimeout(next, 50));
    const flow = window.hardEngFlow;
    const isInStep = (one) => one.startTime >= kept.mark.time && one.startTime < end;
    const tap = Math.max(
      0,
      ...flow.taps
        .filter((one) => isInStep(one) && one.interactionId > 0)
        .map((one) => one.duration),
    );
    const longest = flow.frames
      .filter(isInStep)
      .sort((one, other) => other.blockingDuration - one.blockingDuration)[0];
    const source = [...(longest?.scripts ?? [])].sort(
      (one, other) => other.duration - one.duration,
    )[0]?.sourceURL;
    const url = source ? new URL(source, location.href) : null;
    const script = url?.origin === location.origin ? url.pathname : "";
    kept.times = {
      tap: Math.round(tap),
      frame: Math.round(longest?.blockingDuration ?? 0),
      script,
    };
    return answer({});
  };
  const isMovingNow = (element) =>
    document
      .getAnimations()
      .some((one) => one.playState === "running" && one.effect?.target?.contains(element));
  /** A link to a part of a page opens the page at that part. */
  const showsPart = ({ hash }) => {
    if (hash.length < 2 || hash.startsWith("#/")) return false;
    const part = document.getElementById(decodeURIComponent(hash.slice(1)));
    return part !== null && isInSight(box(part));
  };
  /** A window this wide has a scroll bar that takes room. That of a phone lies over the page. */
  const judgeWidth = (had) => {
    const bar = scrollBar();
    if (innerWidth >= 640 && had !== null && bar !== null && bar !== had) screen("widthJump", 1);
  };
  const least = (...shifts) => Math.min(...shifts.map(Math.abs));
  const pressed = SWITCH_RULES({
    above,
    blame,
    box,
    isClear,
    isMovingNow,
    isOnScreen,
    isShown,
    judgeWidth,
    least,
    screen,
    CONTROLS,
  });
  /** What a new view keeps in its place: the width of the page, each header and menu, and the top of a new page. */
  const judgeViewChange = (from, target) => {
    if (viewKey() === from.key) return;
    const moved = [];
    for (const { bar, name, place, path, was, scroll, rest } of from.tops) {
      const now = bar.isConnected
        ? bar
        : [...document.querySelectorAll("header, nav")].find((other) => barName(other) === name);
      if (!now || !isShown(now) || isMovingNow(now) || moved.some((one) => one.contains(now)))
        continue;
      const rect = box(now);
      if (Math.abs(rect.width - was.width) > 1 || Math.abs(rect.height - was.height) > 1) continue;
      const far = Math.max(
        least(rect.x - was.x, rect.x + scrollX - was.x - scroll[0], rect.x - rest.x),
        least(rect.y - was.y, rect.y + scrollY - was.y - scroll[1], rect.y - rest.y),
      );
      if (far > 1) {
        moved.push(now);
        add(place, "barMoved", Math.round(far), path);
      }
    }
    judgeWidth(from.bar);
    const isNewPage = from.link && pageAt() !== from.page && !kept.views.has(viewKey());
    if (isNewPage && target && scrollY > 4 && !showsPart(from.link)) {
      add(target.place, "notAtTop", 1, target.way);
    }
  };
  const isHeader = (element) =>
    element.matches("[aria-expanded], summary, [role=tab]") ||
    element.closest("[role=tablist]") !== null ||
    (element.closest("header, nav") !== null && element.closest("main, [role=main]") === null);
  /** A button that opens a part above itself moves down by that part. */
  const isOpen = (item) =>
    item.isConnected && (item.open || item.getAttribute("aria-expanded") === "true");
  /** The open items of an accordion above the pressed one. One that closes by itself moves the ones below it. */
  const openAbove = (target) =>
    [...document.querySelectorAll("details[open], [aria-expanded=true]")].filter(
      (item) =>
        !item.contains(target) &&
        item.compareDocumentPosition(target) & Node.DOCUMENT_POSITION_FOLLOWING,
    );
  const showsAbove = (button) => {
    const part = document.getElementById(button.getAttribute("aria-controls") ?? "");
    return Boolean(part && part.compareDocumentPosition(button) & Node.DOCUMENT_POSITION_FOLLOWING);
  };
  const done = async () => {
    // A load of a whole new page drops all that was kept, and such a step has nothing to compare.
    if (!kept.watch) return answer({});
    kept.watch.isOver = true;
    kept.watch.observer.disconnect();
    // A view that stays empty is what the step asked for, and no blank frame on the way.
    if (kept.watch.wasBlank && !isBlank(mainOf())) screen("blankFrame", 1);
    for (const [bar, name, place, path] of kept.bars) {
      if (bar.isConnected) continue;
      if (
        [...document.querySelectorAll(BARS)].some(
          (other) => isShown(other) && barName(other) === name,
        )
      )
        add(place, "remount", 1, path);
    }
    for (const [popup, seen] of kept.watch.popups) {
      if (popup.isConnected && !seen.moves) blame(popup, "noMotion", 1);
    }
    const key = viewKey();
    const first = kept.views.get(key);
    if (first && kept.during.key === key) {
      shownRegions().forEach(({ region, count }, at) => {
        const whole = first[at]?.count ?? 0;
        const low = kept.during.counts[at] ?? 0;
        if (whole >= 4 && low * 2 < whole && count * 5 >= whole * 4) blame(region, "shownAgain", 1);
        else if (
          whole >= 4 &&
          first[at].region !== region &&
          !first[at].region.isConnected &&
          region.matches("[role=tabpanel]")
        ) {
          blame(region, "remount", 1);
        }
      });
    }
    judgeViewChange(kept.from, kept.target);
    if (kept.switch && viewKey() === kept.from.key) pressed.judgeSwitch(kept.switch, kept.from.bar);
    pressed.judgeGround(kept.grounds);
    const entrance = kept.watch.entrance;
    if (entrance && viewKey() !== kept.from.key && kept.views.has(viewKey()))
      blame(entrance.element, "entranceAgain", entrance.pale);
    if (viewKey() === kept.from.key) {
      const text = inner(mainOf());
      for (const { place, path, rows, isGone } of kept.watch.lists) {
        if (isGone && rows.filter((row) => text.includes(row)).length >= rows.length - 1)
          add(place, "listBlanked", 1, path);
      }
    }
    if (kept.toggle && isTabPress(kept.toggle))
      add(kept.target.place, "tabsNoRole", 1, kept.target.way);
    if (kept.watch.deaf) screen("tapLost", kept.watch.deaf);
    if (kept.watch.fade) blame(kept.watch.fade.element, "wholeFade", kept.watch.fade.time);
    // A button under a list moves as the list grows or shrinks. A header or tab that moves when pressed is a fault.
    const target = kept.target;
    if (
      target &&
      isHeader(target.element) &&
      target.element.isConnected &&
      scrollY === target.scroll
    ) {
      const moved = Math.round(Math.abs(box(target.element).top - target.top));
      const isListMoved = Math.abs(listedAbove(target.element) - target.above) >= moved - 4;
      if (moved > 4 && !isListMoved && !showsAbove(target.element) && target.open.every(isOpen))
        add(target.place, "pressedShift", moved, target.way);
    }
    return answer(kept.times);
  };

  /** Each element that still moves while less motion is asked. An endless movement that is small or evenly paced shows that work goes on. */
  const reduced = () => {
    const rules = new Map();
    const read = (list) => {
      for (const rule of list) {
        if (rule instanceof CSSKeyframesRule)
          rules.set(
            rule.name,
            [...rule.cssRules].flatMap((frame) => [...frame.style]),
          );
        else if (rule.cssRules) read(rule.cssRules);
      }
    };
    for (const sheet of document.styleSheets) {
      try {
        read(sheet.cssRules);
      } catch {}
    }
    for (const element of all()) {
      const style = getComputedStyle(element);
      if (style.animationName === "none" || element.getClientRects().length === 0) continue;
      const listed = (value) => value.split(/, (?![^(]*\))/);
      const durations = listed(style.animationDuration).map(parseFloat);
      const counts = listed(style.animationIterationCount);
      const paces = listed(style.animationTimingFunction);
      const isMoving = listed(style.animationName).some(
        (name, at) =>
          (durations[at % durations.length] ?? 0) > 0.05 &&
          !(counts[at % counts.length] === "infinite" && paces[at % paces.length] === "linear") &&
          rules.get(name)?.some((one) => MOVES.includes(one)),
      );
      const isWork =
        element.closest("[aria-busy=true], [role=progressbar], progress, [role=status]") ||
        (counts.every((count) => count === "infinite") && box(element).width <= 48);
      if (isMoving && !isWork) blame(element, "reducedMotion", 1);
    }
    return answer({});
  };

  const moments = {
    held,
    after,
    failed: () => answer({ signs: loadingSigns(), view: view() }),
    before,
    during,
    timed,
    done,
    reduced,
  };
  const told = await moments[asked.moment]();
  const flow = window.hardEngFlow;
  if (flow) flow.seen = Object.assign(flow.seen, kept);
  return told;
})(ASKED);
