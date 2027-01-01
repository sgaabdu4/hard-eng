(async (targets) => {
  const isListed = IS_LISTED;
  const LISTED = 5000;
  const LONGEST = 4000;
  const FRAME_PARTS = {
    header: "header, [role=banner]",
    nav: "nav, [role=navigation]",
    footer: "footer, [role=contentinfo]",
    aside: "aside, [role=complementary]",
  };
  const MAIN = "main, [role=main], dialog, [role=dialog]";
  const UNSEEN = "iframe, frame, object, embed, canvas, video, audio";
  const UNDRAWN = "script, style, template, noscript, link, meta";
  /** A place says the same as the box, and the one that is not set follows the height of the page. */
  const PLACES = /^(top|right|bottom|left|inset-.*)$/;
  const BUILD_ATTRIBUTES = /^(class|style|nonce|integrity|data-.*)$/;
  const digest = (text) => {
    let hash = 0xcbf29ce484222325n;
    for (const byte of new TextEncoder().encode(text)) {
      hash = BigInt.asUintN(64, (hash ^ BigInt(byte)) * 0x100000001b3n);
    }
    return hash.toString(16).padStart(16, "0");
  };
  /** The browser makes the name of a blob anew at each opening. */
  const steady = (text) =>
    text
      .replaceAll(location.origin, "")
      .replace(/blob:\/[0-9a-f-]{36}/g, "blob:")
      // React numbers the parts of a page in the order in which its answers come.
      .replace(/_[rR]_[0-9a-zA-Z]*_|[:\u00ab]r[0-9a-z]+[:\u00bb]/g, "react-id");
  const words = (text) => (text ?? "").replace(/\s+/g, " ").trim();
  const ownText = (element) =>
    words(
      [...element.childNodes]
        .filter((node) => node.nodeType === 3)
        .map((node) => window[Symbol.for("hard-eng-long")]?.get(node) ?? node.data)
        .join(" "),
    );
  const firstText = (element) => {
    for (const inside of element.querySelectorAll("*")) {
      if (ownText(inside)) return ownText(inside);
    }
    return "";
  };
  const shape = (element) =>
    [...element.querySelectorAll("*")]
      .map((inside) => `${inside.localName} ${inside.getAttribute("d") ?? ""}`)
      .join();
  const traits = (element) => {
    const named = [
      "id",
      "role",
      "name",
      "aria-label",
      "alt",
      "title",
      "placeholder",
      "href",
      "src",
    ].map((name) => steady(element.getAttribute(name) ?? ""));
    const all = [...named, ownText(element)];
    if (all.some(Boolean)) return all;
    return [firstText(element) || shape(element) || (element.getAttribute("class") ?? "")];
  };
  const label = (element) => {
    const tag = /^[a-z][a-z0-9-]{0,39}$/.test(element.localName) ? element.localName : "element";
    return `${tag}-${digest(JSON.stringify(traits(element)))}`;
  };
  const above = (element) => element.parentElement ?? element.getRootNode().host ?? null;

  const everyElement = [];
  const walk = (parent) => {
    for (const element of parent.children) {
      // A script holds data of the page that can differ at each opening, and shows nothing.
      if (element.matches(UNDRAWN)) continue;
      everyElement.push(element);
      if (element.shadowRoot) walk(element.shadowRoot);
      walk(element);
    }
  };
  if (document.body) {
    everyElement.push(document.body);
    walk(document.body);
  }

  const parts = new Map();
  const partCounts = new Map();
  const insideMain = new WeakMap();
  /** Each answer is kept for the elements inside, so that a deep page stays cheap. */
  const isInMain = (element) => {
    if (!insideMain.has(element)) {
      const outer = above(element);
      insideMain.set(element, outer !== null && (outer.matches(MAIN) || isInMain(outer)));
    }
    return insideMain.get(element);
  };
  const kindOf = (element) => {
    if (element === document.body) return "page";
    if (isInMain(element)) return null;
    if (element.matches(MAIN)) return "main";
    return Object.keys(FRAME_PARTS).find((name) => element.matches(FRAME_PARTS[name])) ?? null;
  };
  const partOf = (element) => {
    for (let at = element; at; at = above(at)) {
      if (parts.has(at)) return parts.get(at);
      const kind = kindOf(at);
      if (kind) {
        const title = at.getAttribute("aria-label");
        const name = title && kind in FRAME_PARTS ? `${kind}-${digest(title)}` : kind;
        const count = (partCounts.get(name) ?? 0) + 1;
        partCounts.set(name, count);
        parts.set(at, count === 1 ? name : `${name}-${count}`);
        return parts.get(at);
      }
    }
    return "page";
  };
  const placesAmong = new WeakMap();
  /** The place of an element among its siblings, counted once for all of them until one moves. */
  const placeAmong = (element) => {
    const { children } = element.parentElement ?? element.getRootNode();
    // Without a place yet, `children[undefined]` would find an element by that id.
    const isKnown = placesAmong.has(element) && children[placesAmong.get(element)] === element;
    if (!isKnown) [...children].forEach((child, place) => placesAmong.set(child, place));
    return placesAmong.get(element);
  };
  /** The way to an element for a person: it holds no text of the page. */
  const way = (element) => {
    const steps = [];
    for (let at = element; at && at !== document.body; at = above(at)) {
      const tag = /^[a-z][a-z0-9-]{0,39}$/.test(at.localName) ? at.localName : "*";
      steps.unshift(`${tag}:nth-child(${placeAmong(at) + 1})`);
    }
    return ["body", ...steps].join(" > ");
  };
  /** The way to a part that jumped, with its first and its last place: from the left and from the top. */
  const wayOfJump = ({ element, was, now }) =>
    `${way(element)} (${[was.left, was.top, now.left, now.top].map(Math.round).join(" ")})`;
  const places = new Map();
  const labelCounts = new Map();
  const members = new Map();
  for (const element of everyElement) {
    const part = partOf(element);
    const name = label(element);
    const key = `${part} ${name}`;
    const count = (labelCounts.get(key) ?? 0) + 1;
    labelCounts.set(key, count);
    const place = { part, element: count === 1 ? name : `${name}-${count}` };
    places.set(element, place);
    if (!members.has(part)) members.set(part, []);
    members.get(part).push(element);
  }

  const state = window[Symbol.for("hard-eng")];
  if (state) Object.assign(state, { names: places, wayOfJump });
  if (targets === "names") return "";

  const styleOf = (element, pseudo) => {
    const style = getComputedStyle(element, pseudo);
    if (pseudo && ["none", "normal"].includes(style.content)) return "";
    // A variable shows only through a property that uses it, and the browser lists variables in another order at each load.
    const names = [...style].filter((name) => !name.startsWith("--") && !PLACES.test(name));
    return names.map((name) => `${name}:${style.getPropertyValue(name)}`).join(";");
  };
  const partsOfLook = new Map();
  const ownLook = (element) => {
    if (!partsOfLook.has(element)) partsOfLook.set(element, JSON.stringify(lookOf(element)));
    return partsOfLook.get(element);
  };
  const lookOf = (element) => {
    const box = element.getBoundingClientRect();
    const attributes = [...element.attributes]
      .filter(({ name }) => !BUILD_ATTRIBUTES.test(name))
      .map(({ name, value }) => [name, value])
      .sort();
    const styles = [null, "::before", "::after"].map((pseudo) => styleOf(element, pseudo));
    const size = [box.width, box.height];
    return [
      element.localName,
      attributes,
      ownText(element),
      element.value,
      element.checked,
      size,
      styles,
    ];
  };
  // A resized page is read only for its faults, so it needs no digest of a look.
  const isResized = targets === null;
  const digestOf = async (elements) => {
    if (isResized) return "";
    const order = new Map(elements.map((element, at) => [element, at]));
    const text = steady(
      JSON.stringify(elements.map((element) => [order.get(above(element)), ownLook(element)])),
    );
    const bytes = await crypto.subtle.digest("SHA-256", new TextEncoder().encode(text));
    return [...new Uint8Array(bytes)].map((byte) => byte.toString(16).padStart(2, "0")).join("");
  };
  // Whole pixels, because a part of one is not seen.
  const shapeOf = async (element) => {
    const box = element.getBoundingClientRect();
    const numbers = [box.left + scrollX, box.top + scrollY, box.width, box.height].map(Math.round);
    return [way(element), `${numbers.join(",")} ${(await digestOf([element])).slice(0, 16)}`];
  };
  const printOf = async (name, elements) => {
    if (/^(page|main)(-|$)/.test(name)) return "ownContent";
    if (elements.some((element) => element.matches(UNSEEN))) return "hidden";
    return { digest: await digestOf(elements) };
  };
  const partFacts = {};
  for (const [name, elements] of members) {
    const names = [...elements.map((element) => places.get(element).element), "screen"];
    partFacts[name] = { print: await printOf(name, elements), elements: names };
  }

  const reach = (path, from) => {
    let root = from;
    let element = null;
    for (const selector of [path].flat()) {
      element = root?.querySelector(selector) ?? null;
      root = element?.shadowRoot;
    }
    return element;
  };
  /** True when the way to the element goes into a frame of another site, whose content is not the project's. */
  const isForeign = (target) => {
    let from = document;
    for (const path of target.slice(0, -1)) {
      const frame = reach(path, from);
      if (frame?.contentDocument === null) return true;
      from = frame?.contentDocument;
    }
    return false;
  };
  const find = (path) => {
    const found = reach(path, document);
    // The audit also names the root and what draws nothing, such as a `meta`, which no part holds.
    let element = found;
    while (element && !places.has(element)) element = above(element);
    element ??= found && document.body;
    return places.has(element) ? { ...places.get(element), way: way(element) } : null;
  };
  /** True when the page itself keeps each person from the element: it is inert, or an open window or list holds it back. */
  const isBehind = (path) => {
    const element = reach(path, document);
    const modal = layout.openWindows().at(-1);
    const holders = [];
    for (let at = element; at; at = above(at)) holders.push(at);
    // An open list that holds the focus hides the page behind it only from a screen reader, and no key leads there.
    const list = document.activeElement?.closest(
      "[role=menu], [role=listbox], [role=dialog], [role=alertdialog]",
    );
    if (list && holders.some((one) => one.matches("[aria-hidden=true]") && !one.contains(list)))
      return true;
    return (
      holders.some((one) => one.matches("[inert]")) ||
      (modal !== undefined && !holders.includes(modal) && !element.contains(modal))
    );
  };
  const place = (target) => {
    const [first, ...inner] = target;
    const outer = find(first);
    if (!outer || inner.length === 0)
      return (
        outer && {
          ...outer,
          isBehind: isBehind(first),
          contrast: layout.contrast(reach(first, document)),
        }
      );
    return {
      ...outer,
      isBehind: isBehind(first),
      element: `${outer.element}-in-${digest(JSON.stringify(inner))}`,
      isForeign: isForeign(target),
      contrast: -1,
    };
  };

  const pageWidth = document.documentElement.clientWidth;
  const isShown = (element) =>
    element.checkVisibility({ visibilityProperty: true, opacityProperty: true });
  const CONTROLS = "a[href], button, input, select, textarea";
  const PAGE_EDGE = { left: -scrollX, right: pageWidth - scrollX, isPage: true };
  /** The box that cuts the element off, or null when a person can scroll to all of it. */
  const edgeOf = (element) => {
    let position = getComputedStyle(element).position;
    for (
      let at = above(element);
      at && at !== document.body && at !== document.documentElement;
      at = above(at)
    ) {
      const style = getComputedStyle(at);
      const isHolder = [style.transform, style.filter, style.perspective].some(
        (value) => value !== "none",
      );
      const isPassed =
        position === "fixed" || (position === "absolute" && style.position === "static");
      if (isPassed && !isHolder) continue;
      position = style.position;
      if (style.overflowX === "visible" || style.display === "inline") continue;
      const isReadable = at.clientWidth > 1 && style.textOverflow !== "ellipsis";
      if (style.overflowX === "auto" || style.overflowX === "scroll" || !isReadable) return null;
      const left = at.getBoundingClientRect().left + at.clientLeft;
      return { left, right: left + at.clientWidth, isPage: false };
    }
    return PAGE_EDGE;
  };
  const isLeftOut = (element) => {
    for (let at = element; at; at = above(at)) {
      if (at.inert || at.getAttribute("aria-hidden") === "true") return true;
    }
    return false;
  };
  const past = (element) => {
    const box = element.getBoundingClientRect();
    const edge = edgeOf(element);
    if (!edge || box.width === 0 || box.height === 0 || box.right <= edge.left) return 0;
    const pixels = Math.round(Math.max(box.right - edge.right, edge.left - box.left));
    if (edge.isPage) return pixels;
    const isCutOff =
      pixels > 1 && (element.matches(CONTROLS) || ownText(element) !== "") && !isLeftOut(element);
    return isCutOff ? pixels : 0;
  };
  const chain = function* (element) {
    for (let at = element; at && at !== document.body; at = above(at)) yield at;
  };
  /** A strip that moves without end shows each of its items in its turn. */
  const moving = new Set(
    document
      .getAnimations()
      .filter((one) => one.effect?.getComputedTiming().iterations === Infinity)
      .filter((one) =>
        one.effect
          .getKeyframes()
          .some((frame) => ["transform", "translate"].some((name) => name in frame)),
      )
      .map((one) => one.effect.target),
  );
  const isHidden = (element) => {
    const { clipPath, clip } = getComputedStyle(element);
    return /^(inset\((50|100)%|circle\(0)/.test(clipPath) || /^rect\((0px|1px)/.test(clip);
  };
  /** A link to a place of this page that stands aside until it has the focus. */
  const comesWithFocus = (element) => {
    if (
      !element.matches('a[href^="#"]') ||
      !["absolute", "fixed"].includes(getComputedStyle(element).position)
    )
      return false;
    element.focus({ preventScroll: true });
    const box = element.getBoundingClientRect();
    element.blur();
    return box.left >= 0 && box.right <= pageWidth;
  };
  /** A box that stands wholly beside the screen and is moved there, such as a closed drawer. */
  const isParked = (element) => {
    const box = element.getBoundingClientRect();
    if (box.left < pageWidth && box.right > 0) return false;
    const around = [...chain(element)].map((at) => getComputedStyle(at));
    return (
      around.some((one) => one.position === "fixed") &&
      around.some((one) => one.transform !== "none" || one.translate !== "none")
    );
  };
  /** One of the equal slides of a carousel, which a script moves by the style of their track. */
  const isSlide = (element) =>
    [...chain(element)].some((slide) => {
      const track = slide.parentElement;
      if (
        !track ||
        !(track.style.transform || track.style.translate) ||
        getComputedStyle(slide).flexShrink !== "0"
      )
        return false;
      const width = slide.getBoundingClientRect().width;
      const alike = [...track.children].filter(
        (one) => Math.abs(one.getBoundingClientRect().width - width) <= 1,
      );
      return (
        alike.length > 1 &&
        getComputedStyle(track).display === "flex" &&
        width <= (track.parentElement ?? track).clientWidth
      );
    });
  /** A layer that lies on the same text and shows a part of it, such as stars that are half filled. */
  const isCopy = (element) => {
    if (ownText(element) === "" || getComputedStyle(element).position !== "absolute") return false;
    const [first] = textRects(element);
    return [...(element.parentElement?.children ?? [])].some((other) => {
      const [its] = textRects(other);
      return (
        other !== element &&
        ownText(other) === ownText(element) &&
        first &&
        its &&
        Math.abs(its.left - first.left) <= 1 &&
        Math.abs(its.top - first.top) <= 1
      );
    });
  };
  const isMeant = (element) =>
    [...chain(element)].some((at) => moving.has(at) || isHidden(at)) ||
    isParked(element) ||
    isSlide(element) ||
    isCopy(element) ||
    comesWithFocus(element);

  const textRects = (element) =>
    [...element.childNodes]
      .filter((node) => node.nodeType === 3 && node.data.trim() !== "")
      .flatMap((node) => {
        const range = document.createRange();
        range.selectNodeContents(node);
        return [...range.getClientRects()].filter((rect) => rect.width > 0 && rect.height > 0);
      });
  let inked;
  const drawn = () => {
    inked ??= everyElement.filter(isShown).flatMap((element) => {
      const own = element.matches("img, svg, input, select, textarea, button")
        ? [element.getBoundingClientRect()]
        : [];
      return [...textRects(element), ...own].map((rect) => ({ element, rect }));
    });
    return inked;
  };
  const isBordered = (element) => {
    const style = getComputedStyle(element);
    return parseFloat(style.borderRightWidth) >= 1 && style.borderRightStyle !== "none";
  };
  /** True when text that leaves its box is cut, stands on something else, or crosses a drawn border. */
  const isHarm = (element) => {
    const box = element.getBoundingClientRect();
    const style = getComputedStyle(element);
    const rects = textRects(element);
    const past = rects.filter((rect) => rect.right > box.right + 1);
    if (past.length === 0) return false;
    if (style.overflowX !== "visible") return true;
    const edge = edgeOf(element);
    if (edge && past.some((rect) => rect.right > edge.right + 1)) return true;
    for (let at = above(element); at && at !== document.body; at = above(at)) {
      if (isBordered(at) && past.some((rect) => rect.right > at.getBoundingClientRect().right))
        return true;
    }
    return drawn().some(
      (other) =>
        other.element !== element &&
        !element.contains(other.element) &&
        past.some((rect) => {
          const across =
            Math.min(rect.right, other.rect.right) - Math.max(box.right, other.rect.left);
          const down =
            Math.min(rect.bottom, other.rect.bottom) - Math.max(rect.top, other.rect.top);
          return across > 1 && down > 4;
        }),
    );
  };

  const isClearFilter = (style) => /\bopacity\(0\)/.test(style.filter);
  /** Whether the element is one of the names that a Flutter page lays over its canvas for a screen reader: a filter makes them clear. */
  const undrawn = new Map();
  const isUndrawn = (element) => {
    if (!element) return false;
    if (!undrawn.has(element))
      undrawn.set(
        element,
        (element.localName === "flt-semantics" && isClearFilter(getComputedStyle(element))) ||
          isUndrawn(above(element)),
      );
    return undrawn.get(element);
  };

  // A heading of one long line may run into free space. Other text that leaves its box is too wide.
  const HEADINGS = "h1, h2, h3, h4, h5, h6, [role=heading]";
  /** Whether its text or its parts leave the element, and not a ring or a touch area that only its style draws. */
  const hasWideParts = (element) => {
    const { left, right } = element.getBoundingClientRect();
    const range = document.createRange();
    range.selectNodeContents(element);
    return [...range.getClientRects()].some(
      (rect) => rect.width > 0 && (rect.right > right + 1 || rect.left < left - 1),
    );
  };
  const overflow = [];
  const told = new Map();
  for (const element of everyElement) {
    const outer = told.get(above(element)) ?? 0;
    told.set(element, outer);
    if (!isShown(element) || isUndrawn(element)) continue;
    const beyond = past(element);
    const edge = beyond > 0 && isMeant(element) ? 0 : beyond;
    if (edge > 0 && outer >= edge) continue;
    if (edge > 0) {
      told.set(element, edge);
      overflow.push({ ...places.get(element), way: way(element), pixels: edge });
      continue;
    }
    const style = getComputedStyle(element);
    const extra = element.scrollWidth - element.clientWidth;
    const isCut =
      style.overflowX === "visible" || style.overflowX === "hidden" || style.overflowX === "clip";
    if (
      extra > 1 &&
      element.clientWidth > 1 &&
      ownText(element) &&
      hasWideParts(element) &&
      isCut &&
      style.textOverflow !== "ellipsis" &&
      !isMeant(element) &&
      (!element.closest(HEADINGS) || isHarm(element))
    ) {
      overflow.push({ ...places.get(element), way: way(element), pixels: extra });
    }
  }

  const layout = LAYOUT({
    everyElement,
    places,
    way,
    above,
    isShown,
    isUndrawn,
    ownText,
    textRects,
    pageWidth,
    moving,
  });

  const CONTENT = "img, svg, canvas, video, iframe, input, select, textarea, button";
  const isContent = (element) => {
    if (!isShown(element)) return false;
    if (element === document.body) return ownText(element) !== "";
    const box = element.getBoundingClientRect();
    return box.width > 0 && box.height > 0 && (element.matches(CONTENT) || ownText(element) !== "");
  };

  /** What cuts an element off by its style alone: nothing of it is painted. */
  const isErased = (style) => {
    const [, inset] = /^inset\(([^)]*)\)/.exec(style.clipPath) ?? [];
    const sides =
      inset
        ?.split(" round ")[0]
        .split(" ")
        .map((side) => (side.endsWith("%") ? parseFloat(side) : 0)) ?? [];
    const [top = 0, right = top, bottom = top, left = right] = sides;
    const isCutToNothing =
      top + bottom >= 100 || right + left >= 100 || /^circle\(0(px|%)?[ )]/.test(style.clipPath);
    return isCutToNothing || isClearFilter(style);
  };
  const root = document.scrollingElement ?? document.documentElement;
  const cuts = (overflow) => overflow === "hidden" || overflow === "clip";
  const isPageCut = [document.documentElement, document.body].some(
    (one) => one && cuts(getComputedStyle(one).overflowX),
  );
  const WHOLE_PAGE = {
    left: -scrollX,
    top: -scrollY,
    right: (isPageCut ? pageWidth : Math.max(root.scrollWidth, pageWidth)) - scrollX,
    bottom: Math.max(root.scrollHeight, innerHeight) - scrollY,
  };
  const SCREEN = { left: 0, top: 0, right: pageWidth, bottom: innerHeight };
  const within = (box, edge) => ({
    left: Math.max(box.left, edge.left),
    top: Math.max(box.top, edge.top),
    right: Math.min(box.right, edge.right),
    bottom: Math.min(box.bottom, edge.bottom),
  });
  /** The page scrolls in place of its body, unless both elements cut or scroll: then the body is a box of its own. */
  const isBox = (style) => style.overflowX !== "visible" || style.overflowY !== "visible";
  const isBodyABox = isBox(getComputedStyle(document.documentElement));
  /** How far a person can scroll back to what lies before the start of a box, also in one that begins at its end. */
  const wayBack = (at, style) => {
    const isTurned = [
      style.flexDirection === "row-reverse" || style.direction === "rtl",
      style.flexDirection === "column-reverse",
    ];
    return {
      x: cuts(style.overflowX)
        ? 0
        : at.scrollLeft + (isTurned[0] ? at.scrollWidth - at.clientWidth : 0),
      y: cuts(style.overflowY)
        ? 0
        : at.scrollTop + (isTurned[1] ? at.scrollHeight - at.clientHeight : 0),
    };
  };
  /** Whether a person can bring some of the element into view: it is on the page, and no box around it cuts all of it off. */
  const isInView = (element) => {
    let box = element.getBoundingClientRect();
    let position = "static";
    for (let at = element; at; at = at.assignedSlot ?? above(at)) {
      const style = getComputedStyle(at);
      if (isErased(style)) return false;
      if (at === element) {
        position = style.position;
        continue;
      }
      if ((at === document.body && !isBodyABox) || at === document.documentElement) continue;
      const isHolder = [style.transform, style.filter, style.perspective].some(
        (value) => value !== "none",
      );
      const isPassed =
        position === "fixed" || (position === "absolute" && style.position === "static");
      if (isPassed && !isHolder) continue;
      position = style.position;
      if (!isBox(style) || style.display === "inline") continue;
      const outer = at.getBoundingClientRect();
      const edge = { left: outer.left + at.clientLeft, top: outer.top + at.clientTop };
      edge.right = edge.left + at.clientWidth;
      edge.bottom = edge.top + at.clientHeight;
      // A person can scroll to what lies past the end of a box that scrolls.
      if (!cuts(style.overflowX) && box.left >= edge.right)
        box = { left: edge.left, right: edge.right, top: box.top, bottom: box.bottom };
      if (!cuts(style.overflowY) && box.top >= edge.bottom)
        box = { left: box.left, right: box.right, top: edge.top, bottom: edge.bottom };
      const back = wayBack(at, style);
      if (box.right <= edge.left && box.right + back.x > edge.left)
        box = { left: edge.left, right: edge.right, top: box.top, bottom: box.bottom };
      if (box.bottom <= edge.top && box.bottom + back.y > edge.top)
        box = { left: box.left, right: box.right, top: edge.top, bottom: edge.bottom };
      box = within(box, edge);
    }
    const seen = within(box, position === "fixed" ? SCREEN : WHOLE_PAGE);
    return seen.right - seen.left > 1 && seen.bottom - seen.top > 1;
  };

  /** A header or footer of an article or a section is content of the page and no part of the site. */
  const sharedKind = (element) => {
    const kind = kindOf(element);
    if (!["header", "nav", "footer"].includes(kind)) return null;
    const owners = kind === "nav" ? "article" : "article, section, aside";
    for (let at = above(element); at && !element.hasAttribute("role"); at = above(at)) {
      if (at.matches(owners)) return null;
    }
    return kind;
  };
  const shared = new Set();
  const isInSharedPart = (element) => {
    for (let at = element; at; at = at.assignedSlot ?? above(at)) {
      if (sharedKind(at)) return true;
    }
    return false;
  };
  for (const element of everyElement.filter(
    (one) => isInSharedPart(one) && isContent(one) && isInView(one),
  )) {
    for (let at = element; at; at = at.assignedSlot ?? above(at)) {
      const kind = sharedKind(at);
      if (kind) shared.add(kind);
    }
  }
  /** A canvas that covers the page and is all that it shows: what it draws cannot be read. */
  const isCanvasOnly = () => {
    const shown = everyElement.filter(isContent).filter((element) => element !== document.body);
    const covers = (element) => {
      const box = element.getBoundingClientRect();
      return (
        element.localName === "canvas" && box.width * box.height >= innerWidth * innerHeight * 0.8
      );
    };
    return shown.some(covers) && shown.every((element) => element.localName === "canvas");
  };

  const jumped = (state?.jumps() ?? [])
    .filter(({ element }) => places.has(element))
    .map((one) => ({
      ...places.get(one.element),
      way: wayOfJump(one),
      rule: "openJump",
      amount: one.far,
    }));

  const visit = performance.getEntriesByType("navigation")[0];
  const lookOfPage = await digestOf(everyElement.filter(isShown));
  return JSON.stringify({
    status: visit?.responseStatus ?? 0,
    origin: location.origin,
    path: location.pathname + location.search,
    hash: location.hash,
    width: innerWidth,
    isBlank: !everyElement.some(isContent),
    isCanvas: isCanvasOnly(),
    look: lookOfPage,
    parts: partFacts,
    shared: [...shared].sort(),
    places: layout.withClicks(() => (targets ?? []).map(place)),
    overflow,
    layout: [...layout.found, ...jumped],
    objects: window[Symbol.for("hard-eng")]?.objects ?? [],
    refused: window[Symbol.for("hard-eng")]?.refused ?? [],
    mayAskAgain: window[Symbol.for("hard-eng")]?.mayAskAgain ?? false,
    elements: isListed
      ? (await Promise.all(everyElement.filter(isShown).slice(0, LISTED).map(shapeOf))).filter(
          ([way]) => way.length <= LONGEST,
        )
      : [],
  });
})(TARGETS);
