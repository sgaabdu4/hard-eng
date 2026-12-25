(page) => {
  const { everyElement, places, way, above, isShown, ownText, pageWidth } = page;
  const NEAR = 4;
  const PANE = { width: 120, height: 60 };
  const SIDES = ["left", "right", "top", "bottom"];
  const CONTROLS = "a[href], button, input:not([type=hidden]), select, textarea, [role=button]";
  const MEDIA = "svg, img, canvas, video, picture";
  const BARS = "header, footer, nav, [role=banner], [role=contentinfo], [role=navigation], [role=toolbar]";
  const found = new Map();
  const add = (element, rule, amount) => {
    const place = element ? places.get(element) : { part: "page", element: "screen" };
    const key = `${place.part} ${place.element} ${rule}`;
    const whole = Math.max(1, Math.round(amount));
    if (whole > (found.get(key)?.amount ?? 0)) {
      found.set(key, { ...place, way: element ? way(element) : "body", rule, amount: whole });
    }
  };
  /** A fault of a whole part, with the way to the element that shows it. */
  const addToPart = (element, rule, amount) => {
    const { part } = places.get(element);
    const key = `${part} screen ${rule}`;
    const whole = Math.max(1, Math.round(amount));
    if (whole > (found.get(key)?.amount ?? 0)) found.set(key, { part, element: "screen", way: way(element), rule, amount: whole });
  };

  const styles = new Map();
  const style = (element) => {
    if (!styles.has(element)) styles.set(element, getComputedStyle(element));
    return styles.get(element);
  };
  const boxes = new Map();
  const box = (element) => {
    if (!boxes.has(element)) boxes.set(element, element.getBoundingClientRect());
    return boxes.get(element);
  };
  const isClear = (colour) => colour === "transparent" || /(^rgba\([^)]*,\s*0|\/\s*0%?)\)$/.test(colour);
  const behind = (element) => {
    for (let at = above(element); at; at = above(at)) {
      const colour = style(at).backgroundColor;
      if (!isClear(colour)) return colour;
    }
    return "rgb(255, 255, 255)";
  };
  const drawsSide = (element, side) => {
    const own = style(element);
    const name = side[0].toUpperCase() + side.slice(1);
    if (parseFloat(own[`border${name}Width`]) < 1 || ["none", "hidden"].includes(own[`border${name}Style`])) return false;
    const colour = own[`border${name}Color`];
    return !isClear(colour) && colour !== behind(element);
  };
  const fills = (element) => {
    const own = style(element);
    return own.backgroundImage !== "none" || (!isClear(own.backgroundColor) && own.backgroundColor !== behind(element));
  };
  const isBoxed = (element) => fills(element) || style(element).boxShadow !== "none" || SIDES.some((side) => drawsSide(element, side));

  /** False for what a person does not see: hidden, of no size, or cut to nothing for a screen reader. */
  const seen = new Map();
  const isSeen = (element) => {
    if (!seen.has(element)) {
      const own = style(element);
      const parent = above(element);
      const isCutAway =
        own.clipPath !== "none" ||
        (own.overflowX !== "visible" && own.display !== "inline" && (element.clientWidth <= 1 || element.clientHeight <= 1));
      seen.set(element, isShown(element) && !isCutAway && (!parent || parent === document.documentElement || isSeen(parent)));
    }
    return seen.get(element);
  };
  const hasArea = (rect) => rect.width > 0 && rect.height > 0;
  const textRects = (element) =>
    [...element.childNodes]
      .filter((node) => node.nodeType === 3 && node.data.trim() !== "")
      .flatMap((node) => {
        const range = document.createRange();
        range.selectNodeContents(node);
        return [...range.getClientRects()].filter(hasArea);
      });

  const shown = everyElement.filter((element) => element !== document.body && isSeen(element) && hasArea(box(element)));
  const holds = (outer, element) => {
    for (let at = element; at; at = above(at)) if (at === outer) return true;
    return false;
  };
  /** All that a person can see of a page: its texts, its pictures and the controls that draw a box. */
  const ink = [];
  for (const element of everyElement) {
    if (!isSeen(element) || element.matches("script, style, noscript, option") || element.closest("svg svg, svg *")) continue;
    for (const rect of textRects(element)) ink.push({ element, rect, kind: "text" });
    if (element === document.body || !hasArea(box(element))) continue;
    if (element.matches(MEDIA)) ink.push({ element, rect: box(element), kind: "media" });
    else if (element.matches(CONTROLS) && isBoxed(element)) ink.push({ element, rect: box(element), kind: "control" });
  }

  const isPlaced = (element, outer) => {
    for (let at = element; at && at !== outer; at = above(at)) {
      if (["absolute", "fixed"].includes(style(at).position) || at.localName === "legend") return true;
    }
    return false;
  };

  const scrollBoxes = () => {
    for (const element of shown) {
      if (!["auto", "scroll"].includes(style(element).overflowY) || element.scrollHeight <= element.clientHeight + 1) continue;
      let holder = element;
      let rows = [];
      while (holder) {
        const inside = [...holder.children].filter(
          (child) => hasArea(box(child)) && !["absolute", "fixed", "sticky"].includes(style(child).position),
        );
        const alike = inside.filter((child) => child.localName === inside[0].localName);
        if (alike.length >= 3) rows = alike;
        holder = rows.length === 0 && inside.length <= 2 ? inside.at(-1) : null;
      }
      if (rows.length === 0) continue;
      const short = box(rows[0]).height - element.clientHeight;
      const map = element.computedStyleMap();
      const isClosed =
        element.clientHeight < 8 && ["height", "max-height"].some((name) => String(map.get(name)) === "0px");
      if (short > 1 && !isClosed) add(element, "shortScroll", short);
    }
  };

  const edges = () => {
    const all = [];
    for (const owner of shown) {
      const rect = box(owner);
      if (rect.width < PANE.width || rect.height < PANE.height || owner.matches(CONTROLS)) continue;
      const own = style(owner);
      const scrolls = (value, content, view) => value !== "visible" && content > view + 1;
      const isMovedDown = scrolls(own.overflowY, owner.scrollHeight, owner.clientHeight);
      const isMovedAside = scrolls(own.overflowX, owner.scrollWidth, owner.clientWidth);
      for (const side of SIDES) {
        const isUpright = side === "left" || side === "right";
        if (isUpright ? isMovedAside : isMovedDown) continue;
        if (!drawsSide(owner, side)) continue;
        const width = parseFloat(own[`border${side[0].toUpperCase() + side.slice(1)}Width`]);
        const inward = side === "left" || side === "top" ? width : -width;
        all.push({ owner, side, rect, at: rect[side] + inward, isUpright });
      }
    }
    return all;
  };
  const gapInside = (rect, edge) => {
    const gaps = { left: rect.left - edge.at, right: edge.at - rect.right, top: rect.top - edge.at, bottom: edge.at - rect.bottom };
    return gaps[edge.side];
  };
  const crosses = (rect, edge) =>
    edge.isUpright
      ? rect.bottom > edge.rect.top && rect.top < edge.rect.bottom
      : rect.right > edge.rect.left && rect.left < edge.rect.right;
  /** The pane on the other side of a divider of `owner` that holds the element. */
  const isNextDoor = (element, edge) => {
    if (!edge.isUpright) return false;
    for (let at = element; at; at = above(at)) {
      if (above(at) !== above(edge.owner) || at === edge.owner) continue;
      const rect = box(at);
      return Math.abs(edge.side === "right" ? rect.left - edge.rect.right : edge.rect.left - rect.right) <= 1;
    }
    return false;
  };
  const flush = () => {
    // Each item is held against the borders around it and the dividers beside it, not against every border of the page.
    const owned = new Map();
    const besides = new Map();
    const holderIds = new Map();
    const keyOf = (holder, at) => {
      if (!holderIds.has(holder)) holderIds.set(holder, holderIds.size);
      return `${holderIds.get(holder)} ${at}`;
    };
    const put = (map, key, edge) => (map.get(key) ?? map.set(key, []).get(key)).push(edge);
    for (const edge of edges()) {
      put(owned, edge.owner, edge);
      if (edge.isUpright) put(besides, keyOf(above(edge.owner), `${edge.side} ${Math.round(edge.rect[edge.side])}`), edge);
    }
    const near = (element) => {
      const all = new Set();
      for (let at = element; at; at = above(at)) {
        for (const edge of owned.get(at) ?? []) all.add(edge);
        const rect = box(at);
        for (const off of [-1, 0, 1]) {
          for (const edge of besides.get(keyOf(above(at), `right ${Math.round(rect.left) + off}`)) ?? []) all.add(edge);
          for (const edge of besides.get(keyOf(above(at), `left ${Math.round(rect.right) + off}`)) ?? []) all.add(edge);
        }
      }
      return all;
    };
    /** False when a box around the item shows only a part of it, such as a line that is scrolled half out. */
    const isWhole = ({ element, rect }) =>
      clippers(element).every((holder) => {
        const inner = innerBox(holder);
        return rect.left >= inner.left - 1 && rect.right <= inner.right + 1 && rect.top >= inner.top - 1 && rect.bottom <= inner.bottom + 1;
      });
    for (const item of ink) {
      if (item.kind === "media" || !isWhole(item)) continue;
      for (const edge of near(item.element)) {
        if (!crosses(item.rect, edge) || (item.kind === "control" && !edge.isUpright)) continue;
        let gap;
        let outer = edge.owner;
        if (holds(edge.owner, item.element)) gap = gapInside(item.rect, edge);
        else if (isNextDoor(item.element, edge)) {
          gap = edge.side === "right" ? item.rect.left - edge.rect.right : edge.rect.left - item.rect.right;
          outer = above(edge.owner);
        } else continue;
        if (gap < -0.5 || gap >= NEAR || isPlaced(item.element, outer)) continue;
        const rect = box(edge.owner);
        const isFullWidth = edge.isUpright && item.rect.left - rect.left < NEAR && rect.right - item.rect.right < NEAR;
        if (isFullWidth && item.kind === "control" && outer === edge.owner) continue;
        add(item.element, "flush", NEAR - Math.max(gap, 0));
      }
    }
  };

  const inkOf = (outer) =>
    ink.filter((item) => (item.element !== outer || item.kind === "text") && holds(outer, item.element));
  const leftmost = (items) => Math.min(...items.map((item) => item.rect.left));
  const barOffset = () => {
    for (const bar of shown) {
      if (!bar.matches("[role=tablist], [role=toolbar], main nav, main header, [role=main] nav, [role=main] header")) continue;
      const rect = box(bar);
      if (rect.width < 200 || rect.height > 96) continue;
      let outer = bar;
      while (above(outer) && !outer.nextElementSibling && above(outer).children.length === 1) outer = above(outer);
      const frame = outer.nextElementSibling;
      if (!frame || !isSeen(frame)) continue;
      const below = box(frame);
      const gap = below.top - box(outer).bottom;
      const isFramed = (drawsSide(frame, "left") && drawsSide(frame, "right")) || fills(frame);
      // A background from edge to edge is the page itself, and has no edge to line up with.
      const isEdgeToEdge = below.width >= pageWidth - 1 && !drawsSide(frame, "left");
      if (!isFramed || isEdgeToEdge || gap < -1 || gap > 32 || below.width < 200 || below.height < PANE.height) continue;
      const own = ink.filter((item) => holds(bar, item.element));
      const controls = [...bar.querySelectorAll(CONTROLS)].filter((element) => isSeen(element) && hasArea(box(element)));
      const starts = [...own, ...controls.map((element) => ({ rect: box(element) }))];
      const inside = inkOf(frame);
      if (starts.length === 0 || inside.length === 0) continue;
      const left = leftmost(starts);
      const right = Math.max(...starts.map((item) => item.rect.right));
      const isCentred = left - rect.left > 8 && Math.abs(left - rect.left - (rect.right - right)) <= NEAR;
      const texts = own.filter((item) => item.kind === "text");
      const mine = texts.length ? [left, leftmost(texts)] : [left];
      if (fills(bar)) mine.push(rect.left);
      const theirs = [below.left, below.left + parseFloat(style(frame).borderLeftWidth), leftmost(inside)];
      const off = Math.min(...mine.flatMap((one) => theirs.map((other) => Math.abs(one - other))));
      // Actions at the far end of a bar line up with that end.
      if (!isCentred && left - rect.left <= 64 && off > NEAR) add(bar, "barOffset", off);
    }
  };

  /** An icon sits inside its button, and either edge can be the one that lines up. */
  const withControl = (item, bar) => {
    const control = item.element.closest(CONTROLS);
    return control && control !== bar && holds(bar, control) ? [item.rect, box(control)] : [item.rect];
  };
  const bars = () => {
    const all = shown.filter((element) => element.matches(BARS) && box(element).height <= 96);
    for (const bar of all) {
      const rect = box(bar);
      const inner = bar.clientHeight;
      for (const control of bar.querySelectorAll(CONTROLS)) {
        if (!isSeen(control) || !hasArea(box(control))) continue;
        const isMarked = control.matches("[aria-current], [aria-pressed=true], [aria-selected=true], [aria-expanded=true]");
        const picture = control.querySelector("img");
        const isAvatar = picture && box(picture).width >= box(control).width * 0.6;
        const isIconOnly = control.querySelector("svg, img, i") && !inkOf(control).some((item) => item.kind === "text");
        const own = style(control);
        const hasFill = !isClear(own.backgroundColor) && own.backgroundColor !== behind(control);
        const hasRing = SIDES.every((side) => drawsSide(control, side));
        const isPageBar = rect.width >= pageWidth * 0.8;
        if (isPageBar && isIconOnly && !isMarked && !isAvatar && (hasFill || hasRing)) add(control, "boxedIcon", 1);
        const height = box(control).height;
        if (isPageBar && (hasFill || hasRing) && height > inner * 0.8 && height < inner - 0.5) {
          add(control, "crampedBar", (height * 100) / inner);
        }
      }
      if (rect.left > 0.5 || rect.right < pageWidth - 0.5 || bar.scrollWidth > bar.clientWidth + 1) continue;
      const items = inkOf(bar);
      if (items.length === 0 || items.some((item) => item.rect.left < -0.5 || item.rect.right > pageWidth + 0.5)) continue;
      const first = items.reduce((one, item) => (item.rect.left < one.rect.left ? item : one));
      const last = items.reduce((one, item) => (item.rect.right > one.rect.right ? item : one));
      const lasts = withControl(last, bar);
      const isRow = first.rect.bottom > last.rect.top && first.rect.top < last.rect.bottom;
      if (!isRow || (last.kind === "text" && lasts.length === 1)) continue;
      const lefts = withControl(first, bar).map((one) => one.left);
      const rights = lasts.map((one) => pageWidth - one.right);
      const pairs = lefts.flatMap((left) => rights.map((right) => [left, right]));
      const [left, right] = pairs.reduce((one, pair) => (Math.abs(pair[0] - pair[1]) < Math.abs(one[0] - one[1]) ? pair : one));
      const uneven = Math.abs(left - right);
      if (left <= 64 && right <= 64 && uneven > NEAR) add(bar, "gutter", uneven);
    }
  };

  const longLines = () => {
    if (pageWidth < 1440) return;
    for (const element of shown) {
      if (!element.matches("p, li, dd, blockquote, figcaption") || element.closest("pre, code, table")) continue;
      if (!ownText(element)) continue;
      const range = document.createRange();
      range.selectNodeContents(element);
      const lines = new Map();
      for (const rect of [...range.getClientRects()].filter(hasArea)) {
        const middle = Math.round((rect.top + rect.bottom) / 2 / 8);
        const line = lines.get(middle) ?? { left: rect.left, right: rect.right };
        lines.set(middle, { left: Math.min(line.left, rect.left), right: Math.max(line.right, rect.right) });
      }
      const widths = [...lines.values()].map((line) => line.right - line.left);
      const total = widths.reduce((sum, width) => sum + width, 0);
      const longest = Math.max(0, ...widths);
      const letters = element.textContent.replace(/\s+/g, " ").trim().length;
      if (total > 0 && letters > 180 && (letters * longest) / total > 100) addToPart(element, "stretched", longest);
    }
  };

  const isAside = (element) => {
    const holder = above(element);
    if (!holder) return false;
    const own = style(holder);
    const isRow = own.display.endsWith("flex") && own.flexDirection.startsWith("row");
    const isGrid = own.display.endsWith("grid") && own.gridTemplateColumns.split(" ").length > 1;
    return (isRow && holder.children.length > 1) || isGrid;
  };
  /** The box that sets how wide the content of an element can be. */
  const columnOf = (element) => {
    let at = element;
    while (above(at) && at !== document.body && (/^(inline|contents)/.test(style(at).display) || isAside(at))) at = above(at);
    return box(at);
  };
  const isOfTheFrame = (element) => {
    for (let at = element; at; at = above(at)) {
      if (at.matches("header, footer, [role=banner], [role=contentinfo]") || style(at).position === "fixed") return true;
    }
    return false;
  };
  const narrowColumn = () => {
    if (pageWidth < 1280 || document.documentElement.scrollHeight <= innerHeight * 1.5) return;
    const columns = ink.filter((item) => !isOfTheFrame(item.element)).map((item) => columnOf(item.element));
    if (columns.length === 0) return;
    const width = Math.max(...columns.map((one) => one.right)) - Math.min(...columns.map((one) => one.left));
    if (width <= 480) add(null, "narrow", pageWidth - width);
  };

  const deadScroll = () => {
    const root = document.documentElement;
    const extra = root.scrollHeight - innerHeight;
    const isHeld = [root, document.body].some((element) => style(element).overflowY === "hidden");
    if (extra < 1 || extra > 64 || isHeld) return;
    const isPast = (rect) => rect.bottom + scrollY > innerHeight + 0.5;
    const hasContent =
      ink.some((item) => isPast(item.rect)) ||
      shown.some((element) => isPast(box(element)) && box(element).height < innerHeight / 2 && isBoxed(element));
    if (!hasContent) add(null, "deadScroll", extra);
  };

  const wayBack = () => {
    const steps = location.pathname.split("/").filter(Boolean);
    const isId = /^(\d+|[0-9a-f]{24}|[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12})$/i;
    if (steps.length === 0 || !isId.test(steps.at(-1))) return;
    const above = steps.slice(0, -1).map((_, at) => `/${steps.slice(0, at + 1).join("/")}`);
    const targets = above.length ? above : ["/"];
    const leads = (element) => {
      if (element.matches("dialog *, [role=dialog] *, [aria-label*=breadcrumb i] a, a[rel~=up]")) return true;
      if (element.matches("a[href]")) {
        const url = new URL(element.getAttribute("href"), location.href);
        if (url.origin === location.origin && targets.includes(url.pathname.replace(/(?!^)\/$/, ""))) return true;
      }
      const name = `${element.getAttribute("aria-label") ?? ""} ${element.getAttribute("title") ?? ""} ${element.textContent}`;
      return /\b(back|close|cancel)\b/i.test(name);
    };
    if (!shown.some((element) => element.matches("a[href], button, [role=button]") && leads(element))) add(null, "noWayBack", 1);
  };

  const hiddenSizes = () => {
    for (const element of everyElement) {
      const own = style(element);
      if (own.contentVisibility !== "auto" || element.getClientRects().length === 0) continue;
      const map = element.computedStyleMap();
      const isOpen = (name) => ["auto", "0px"].includes(String(map.get(name)));
      // Chrome tells `auto none` when no size is given: the size of the last drawing, and none before the first.
      if (/^(auto )?none$/.test(own.containIntrinsicHeight) && isOpen("height") && isOpen("min-height") && own.aspectRatio === "auto") {
        add(element, "hiddenSize", 1);
      }
    }
  };

  const smallFields = () => {
    if (pageWidth > 820) return;
    const UNTYPED = ["checkbox", "radio", "range", "button", "submit", "reset", "file", "color", "image", "hidden"];
    for (const element of shown) {
      if (!element.matches("input, select, textarea") || UNTYPED.includes(element.type) || element.disabled) continue;
      const size = parseFloat(style(element).fontSize);
      if (size < 16) add(element, "smallField", 16 - size);
    }
  };

  const unload = () => {
    const kept = window[Symbol.for("hard-eng")];
    if (kept?.unload || document.body.hasAttribute("onunload")) add(null, "unload", 1);
  };

  /** Key frames that animate a size or a place. A panel that opens may animate its height, a progress bar its width. */
  const layoutMotion = () => {
    const LAYOUT_NAMES = /^(min-|max-)?(width|height|block-size|inline-size)$|^(top|right|bottom|left)$|^(inset|margin|padding)/;
    const HEIGHTS = /height|block-size/;
    const sheets = new Map();
    const framesOf = (root) => {
      if (sheets.has(root)) return sheets.get(root);
      const rules = new Map();
      const read = (list) => {
        for (const rule of list) {
          if (rule instanceof CSSKeyframesRule) rules.set(rule.name, [...rule.cssRules].flatMap((frame) => [...frame.style]));
          else if (rule.cssRules) read(rule.cssRules);
        }
      };
      for (const sheet of [...(root.styleSheets ?? []), ...(root.adoptedStyleSheets ?? [])]) {
        try {
          read(sheet.cssRules);
        } catch {}
      }
      sheets.set(root, rules);
      return rules;
    };
    const opens = (element) => {
      for (let at = element; at && at !== document.body; at = above(at)) {
        if (at.matches("details, [data-state]")) return true;
        if (at.id && at.getRootNode().querySelector(`[aria-expanded][aria-controls~="${CSS.escape(at.id)}"]`)) return true;
      }
      return false;
    };
    for (const element of everyElement) {
      const { animationName, animationDuration } = style(element);
      if (animationName === "none" || element.getClientRects().length === 0) continue;
      if (element.closest("progress, [role=progressbar]")) continue;
      const durations = animationDuration.split(", ").map(parseFloat);
      const rules = framesOf(element.getRootNode());
      const moved = animationName
        .split(", ")
        .flatMap((name, at) => ((durations[at % durations.length] ?? 0) > 0.05 ? (rules.get(name) ?? []) : []))
        .filter((name) => LAYOUT_NAMES.test(name));
      if (moved.length === 0 || (moved.every((name) => HEIGHTS.test(name)) && opens(element))) continue;
      add(element, "layoutMotion", 1);
    }
  };

  const innerBox = (element) => {
    const rect = box(element);
    const left = rect.left + element.clientLeft;
    const top = rect.top + element.clientTop;
    return { left, top, right: left + element.clientWidth, bottom: top + element.clientHeight };
  };
  /** The boxes around an element that cut or scroll what is in them, the nearest first. */
  const clippers = (element) => {
    const all = [];
    let position = style(element).position;
    for (let at = above(element); at && at !== document.body && at !== document.documentElement; at = above(at)) {
      const own = style(at);
      const isHolder = own.transform !== "none" || own.filter !== "none";
      if (!isHolder && (position === "fixed" || (position === "absolute" && own.position === "static"))) continue;
      position = own.position;
      if (own.display !== "inline" && (own.overflowX !== "visible" || own.overflowY !== "visible")) all.push(at);
    }
    return all;
  };
  const scrollsAny = (element) => [style(element).overflowX, style(element).overflowY].some((value) => ["auto", "scroll"].includes(value));
  const referred = new Set(
    everyElement.flatMap((element) =>
      ["aria-controls", "aria-describedby"].flatMap((name) => (element.getAttribute(name) ?? "").split(" ").filter(Boolean)),
    ),
  );
  const TEXT_GROUPS = "p, ul, ol, dl, table, pre, blockquote";
  const POPUPS = "dialog, [role=dialog], [role=alertdialog], [role=menu], [role=listbox], [role=tooltip], [role=status], [role=alert], [popover], [aria-modal=true]";
  const allText = (element) => [element, ...element.querySelectorAll("*")].flatMap(textRects);

  /** A heading belongs to what follows it, so more room below it than above it groups it wrong. */
  const adriftHeadings = () => {
    const isInFlow = (element) => isSeen(element) && hasArea(box(element)) && !["absolute", "fixed"].includes(style(element).position);
    const sibling = (element, side) => {
      let at = element[side];
      while (at && !isInFlow(at)) at = at[side];
      return at;
    };
    const before = (element) => {
      for (let at = element; at && !at.matches("body, main"); at = above(at)) {
        let found = sibling(at, "previousElementSibling");
        if (found) {
          while (!found.matches(TEXT_GROUPS) && !isBoxed(found) && found.lastElementChild) found = found.lastElementChild;
          return found;
        }
        if (above(at) && above(at) !== document.body && isBoxed(above(at))) return null;
      }
      return null;
    };
    const edges = (element) => {
      const rects = element.localName === "table" || isBoxed(element) ? [box(element)] : allText(element);
      return { top: Math.min(...rects.map((one) => one.top)), bottom: Math.max(...rects.map((one) => one.bottom)) };
    };
    for (const heading of shown) {
      if (!heading.matches("h2, h3, h4, h5, h6") || isBoxed(heading)) continue;
      const previous = before(heading);
      const next = sibling(heading, "nextElementSibling");
      if (!previous || !next || !previous.matches(TEXT_GROUPS) || !next.matches(TEXT_GROUPS) || isBoxed(previous)) continue;
      // A short line above a heading is its eyebrow or breadcrumb, not the group before it.
      if (box(previous).height < 40 || previous.textContent.trim().length < 40) continue;
      if (box(previous).bottom > box(heading).top + 4 || box(heading).bottom > box(next).top + 4) continue;
      const own = edges(heading);
      const upper = own.top - edges(previous).bottom;
      const lower = edges(next).top - own.bottom;
      if (upper >= -4 && lower - upper >= 8 && lower >= upper * 1.5) add(heading, "headingAdrift", lower - upper);
    }
  };

  const isOpaque = (colour) => !isClear(colour) && !/(rgba\([^)]*,\s*0?\.\d+|\/\s*(0?\.\d+|\d\d?%))\)$/.test(colour);
  /** A positioned box with a control or several lines is a popup that a person opened, not a fault. */
  const isPanel = (element) => element.querySelector(CONTROLS) !== null || allText(element).length > 1;
  const FRAME_BARS = "nav, header, footer, [role=navigation], [role=banner], [role=contentinfo], [role=toolbar], [role=tablist]";
  /** A bar of the frame that stays in its place over the page. A notice that a person closes is none. */
  const isFixedBar = (layer) => {
    const rect = layer.getBoundingClientRect();
    const isBar = layer.matches(FRAME_BARS) || layer.querySelector(FRAME_BARS) !== null;
    return isBar && style(layer).position === "fixed" && rect.width >= innerWidth * 0.9 && rect.height < innerHeight / 2 && isOpaque(style(layer).backgroundColor);
  };
  const canScroll = (element) => {
    for (let at = above(element); at && at !== document.body && at !== document.documentElement; at = above(at)) {
      if (/auto|scroll/.test(style(at).overflowY) && at.scrollHeight > at.clientHeight + 1) return true;
    }
    return false;
  };
  const covered = () => {
    if (shown.some((element) => element.matches("dialog:modal, [aria-modal=true]"))) return;
    const was = { left: scrollX, top: scrollY, behavior: "instant" };
    const done = new Set();
    for (const { element, kind } of ink) {
      // A label that lets clicks through is never what the point hits, though it is on top.
      if (kind !== "text" || done.has(element) || style(element).pointerEvents === "none" || element.closest(`[aria-hidden=true], [inert], ${POPUPS}`)) continue;
      done.add(element);
      const holders = clippers(element);
      for (let line = 0; line < textRects(element).length; line += 1) {
        for (const share of [0.1, 0.3, 0.5, 0.7, 0.9]) {
          let rect = textRects(element)[line];
          if (!rect || rect.width < 8) continue;
          if ((rect.top + rect.bottom) / 2 < 0 || (rect.top + rect.bottom) / 2 >= innerHeight) {
            scrollTo({ left: was.left, top: rect.top + scrollY - innerHeight / 2, behavior: "instant" });
            rect = textRects(element)[line];
          }
          const x = rect.left + rect.width * share;
          const y = (rect.top + rect.bottom) / 2;
          const isCutAway = holders.some((holder) => {
            const inner = holder.getBoundingClientRect();
            return x <= inner.left || x >= inner.right - 1 || y <= inner.top || y >= inner.bottom - 1;
          });
          if (isCutAway) continue;
          const top = element.getRootNode().elementFromPoint(x, y);
          if (!top || holds(top, element) || holds(element, top)) continue;
          const layers = [];
          for (let at = top; at && !holds(at, element); at = above(at)) layers.push(at);
          const bar = layers.find(isFixedBar);
          if (bar && !canScroll(element)) {
            // The first or last line of the page can be one that no scroll brings out from under the bar.
            scrollTo({ left: was.left, top: y + scrollY - innerHeight / 2, behavior: "instant" });
            const again = textRects(element)[line];
            const hit = again && element.getRootNode().elementFromPoint(again.left + again.width * share, (again.top + again.bottom) / 2);
            if (hit && holds(bar, hit)) add(element, "covered", 1);
            continue;
          }
          const isExempt = layers.some((layer) => {
            const { position, opacity } = style(layer);
            if (layer.matches(POPUPS) || position === "fixed" || position === "sticky" || Number(opacity) < 0.9) return true;
            return position === "absolute" && isPanel(layer);
          });
          if (isExempt) continue;
          const isPainted =
            layers.some((layer) => layer.matches("img, video, canvas") || isOpaque(style(layer).backgroundColor)) ||
            textRects(top).some((one) => x > one.left && x < one.right && y > one.top && y < one.bottom);
          if (isPainted) add(element, "covered", 1);
        }
      }
    }
    scrollTo(was);
  };

  /** A fade-in that never ran leaves text see-through on the first screen. */
  const stuckHidden = () => {
    const main = document.querySelector("main, [role=main]");
    for (const element of everyElement) {
      const own = style(element);
      if (own.opacity !== "0" || !["static", "relative"].includes(own.position) || (main && !holds(main, element))) continue;
      const rect = box(element);
      if (rect.width < 100 || rect.height === 0 || rect.top < 0 || rect.top >= innerHeight) continue;
      const parent = above(element);
      if (!parent || (parent !== document.body && !isSeen(parent))) continue;
      if (element.closest(`[aria-hidden=true], [inert], [role=tabpanel], ${POPUPS}`) || referred.has(element.id)) continue;
      if (element.matches(CONTROLS) || element.querySelector(CONTROLS) || element.textContent.trim().length < 80) continue;
      const isStacked = [...parent.children].some((other) => {
        if (other === element || !isSeen(other)) return false;
        const its = box(other);
        return its.left < rect.right && its.right > rect.left && its.top < rect.bottom && its.bottom > rect.top;
      });
      if (!isStacked) add(element, "stuckHidden", 1);
    }
  };

  const openMenus = () => {
    const opened = new Set(
      everyElement
        .filter((element) => element.matches("[aria-expanded=true][aria-controls]"))
        .flatMap((element) => element.getAttribute("aria-controls").split(" ")),
    );
    for (const menu of shown) {
      if (!menu.matches("[role=menu], [role=listbox], [popover]") && !opened.has(menu.id)) continue;
      const { position } = style(menu);
      if (position !== "absolute" && position !== "fixed") continue;
      const rect = box(menu);
      // A menu that is wholly outside is closed: only a part that shows can be cut.
      const cutBy = (inner) => {
        const wide = Math.min(rect.right, inner.right) - Math.max(rect.left, inner.left);
        const high = Math.min(rect.bottom, inner.bottom) - Math.max(rect.top, inner.top);
        if (wide <= 8 || high <= 8) return 0;
        return Math.max(rect.bottom - inner.bottom, inner.top - rect.top, rect.right - inner.right, inner.left - rect.left);
      };
      let cut = 0;
      if (position === "fixed") cut = cutBy({ left: 0, top: 0, right: pageWidth, bottom: innerHeight });
      else {
        for (const holder of clippers(menu)) {
          if (scrollsAny(holder)) break;
          cut = Math.max(cut, cutBy(innerBox(holder)));
        }
      }
      if (cut > 4) add(menu, "menuCut", cut);
    }
  };

  const edgeText = () => {
    for (const { element, rect, kind } of ink) {
      const isAtEdge = (rect.left > -0.5 && rect.left < 1.5) || (rect.right > pageWidth - 1.5 && rect.right < pageWidth + 0.5);
      if (kind !== "text" || !isAtEdge) continue;
      const block = element.closest("p, li, h1, h2, h3, h4, h5, h6, td, dd, blockquote, figcaption, label") ?? element;
      if (block.textContent.trim().length < 40) continue;
      let isMoved = false;
      for (let at = element; at && at !== document.body; at = above(at)) {
        const own = style(at);
        if (own.transform !== "none" || (own.overflowX !== "visible" && at.scrollWidth > at.clientWidth + 1)) isMoved = true;
      }
      if (!isMoved) add(element, "edgeText", 1);
    }
  };

  /** An image that failed to load is a failed request. One with no source asks for nothing. */
  const noImages = () => {
    for (const element of shown) {
      if (element.localName !== "img" || element.hasAttribute("src") || element.getAttribute("srcset")) continue;
      // A lazy loader keeps the address here until the image comes near the screen.
      if (element.dataset.src || element.dataset.srcset) continue;
      if (!element.closest("picture")?.querySelector("source[srcset]")) add(element, "noImage", 1);
    }
  };

  const cutControls = () => {
    const opensMore = (holder, control) =>
      [holder, holder.parentElement].some(
        (around) =>
          around &&
          [...around.querySelectorAll("a, button, [role=button]")].some(
            (one) => one !== control && (one.hasAttribute("aria-expanded") || /\b(more|show|expand|all)\b/i.test(one.textContent)),
          ),
      );
    for (const control of shown) {
      if (!control.matches(CONTROLS) || (control.localName === "a" && control.querySelector(MEDIA))) continue;
      if (control.closest(`[aria-hidden=true], [inert], details, ${POPUPS}`)) continue;
      const rect = box(control);
      for (const holder of clippers(control)) {
        if (scrollsAny(holder)) break;
        if (style(holder).overflowY === "visible") continue;
        const inner = innerBox(holder);
        const cut = Math.max(rect.bottom - inner.bottom, inner.top - rect.top);
        if (cut < 8) continue;
        const isClamped = style(holder).webkitLineClamp !== "none";
        // A panel that is parked outside its box is closed, not cut.
        let isParked = false;
        if (cut >= rect.height) {
          for (let at = control; at && at !== holder; at = above(at)) {
            if (style(at).transform !== "none" || ["absolute", "fixed"].includes(style(at).position)) isParked = true;
          }
        }
        const isMeant = isClamped || isParked || referred.has(holder.id) || opensMore(holder, control);
        if (holder.clientHeight > 40 && !isMeant) add(control, "controlCut", cut);
        break;
      }
    }
  };

  /** Taps each small fold button and its heading, and puts the section back. */
  const foldHeaders = async () => {
    const HEADINGS = "h1, h2, h3, h4, h5, h6, [role=heading]";
    const pause = () => new Promise((done) => setTimeout(done, 50));
    const small = shown.filter((control) => {
      if (!control.matches("button[aria-expanded]:not([aria-haspopup]), [role=button][aria-expanded]:not([aria-haspopup])")) return false;
      const bar = control.closest("header");
      if (control.closest("nav, [role=navigation], [role=banner], [role=toolbar], [role=menubar]")) return false;
      if (bar && !bar.closest("section, article")) return false;
      return box(control).width <= 56 && control.textContent.trim().length <= 2;
    });
    for (const control of small.slice(0, 10)) {
      const row = [above(control), above(above(control) ?? control)].find((one) => one?.querySelector(HEADINGS));
      const heading = row?.querySelector(HEADINGS);
      if (!heading || !above(row) || box(row).height > 96 || !isSeen(heading)) continue;
      if (heading.contains(control) || heading.closest("a, button") || heading.querySelector("a, button")) continue;
      const card = above(row);
      const state = () => control.getAttribute("aria-expanded");
      const before = state();
      const height = box(card).height;
      const tap = async (element) => {
        element.click();
        await pause();
      };
      await tap(control);
      const isFlipped = state() !== before;
      // A popup opens over the page. Only a panel that takes room in the card is a fold-away.
      const isFold = isFlipped && Math.abs(card.getBoundingClientRect().height - height) >= 8;
      if (isFlipped) await tap(control);
      if (!isFold) continue;
      await tap(heading);
      if (state() === before) add(control, "foldHeader", 1);
      else await tap(control);
    }
    return [...found.values()];
  };

  let paint;
  /** Any colour of the page as red, green, blue and alpha, as the browser itself draws it. */
  const rgba = (colour) => {
    paint ??= new OffscreenCanvas(1, 1).getContext("2d", { willReadFrequently: true });
    paint.clearRect(0, 0, 1, 1);
    paint.fillStyle = colour;
    paint.fillRect(0, 0, 1, 1);
    const [red, green, blue, alpha] = paint.getImageData(0, 0, 1, 1).data;
    return [red, green, blue, alpha / 255];
  };
  const over = (top, base) => [0, 1, 2].map((at) => top[at] * top[3] + base[at] * (1 - top[3])).concat(1);
  const light = (colour) =>
    [0.2126, 0.7152, 0.0722].reduce((sum, share, at) => {
      const one = colour[at] / 255;
      return sum + share * (one <= 0.04045 ? one / 12.92 : ((one + 0.055) / 1.055) ** 2.4);
    }, 0);
  /** The colours that one box lays under a text, bottom first, or null when they are not known. */
  const layersOf = (own) => {
    const plain = [rgba(own.backgroundColor)];
    const image = own.backgroundImage;
    const all = plain[0][3] > 0 ? [plain] : [];
    if (image === "none") return all;
    const isWhole = own.backgroundSize.split(", ").every((size) => ["auto", "auto auto", "cover", "100% 100%"].includes(size));
    if (image.includes("url(") || !image.includes("gradient(") || !isWhole) return null;
    // Each gradient lays one of its stops under a text, and the worst of them counts.
    for (const layer of image.split(/,(?= *(?:repeating-)?(?:linear|radial|conic)-gradient)/).reverse()) {
      const stops = layer.match(/(?:rgba?|hsla?|hwb|oklch|oklab|lab|lch|color)\([^()]*\)|#[0-9a-f]{3,8}/gi);
      if (!stops) return null;
      all.push(stops.map(rgba));
    }
    return all;
  };
  /** The layers of a pseudo element behind the whole text: none when it paints nothing there, null when not known. */
  const pseudoLayers = (element, pseudo, texts) => {
    const own = getComputedStyle(element, pseudo);
    if (["none", "normal"].includes(own.content) || own.display === "none" || own.visibility !== "visible") return [];
    const layers = layersOf(own);
    const isDrawn = layers === null || layers.length > 0 || /[^"'\s]/.test(own.content);
    if (!isDrawn || own.opacity === "0") return [];
    const matrix = new DOMMatrix(own.transform === "none" ? undefined : own.transform);
    if (Math.abs(matrix.a * matrix.d - matrix.b * matrix.c) < 0.001) return [];
    // A pseudo element in the flow stands beside the text of its element, not over it.
    if (!["absolute", "fixed"].includes(own.position)) return [];
    let holder = element;
    while (holder && getComputedStyle(holder).position === "static") holder = above(holder);
    if (!holder || own.position === "fixed" || own.transform !== "none") return null;
    const outer = holder.getBoundingClientRect();
    const size = (name) => parseFloat(own[name]) || 0;
    const left = outer.left + holder.clientLeft + size("left") + size("marginLeft");
    const top = outer.top + holder.clientTop + size("top") + size("marginTop");
    const right = left + size("width") + (own.boxSizing === "border-box" ? 0 : size("paddingLeft") + size("paddingRight"));
    const bottom = top + size("height") + (own.boxSizing === "border-box" ? 0 : size("paddingTop") + size("paddingBottom"));
    if (texts.every((text) => text.right <= left || text.left >= right || text.bottom <= top || text.top >= bottom)) return [];
    const isUnder = Number(own.zIndex) < 0 && texts.every((text) => text.left >= left - 1 && text.right <= right + 1 && text.top >= top - 1 && text.bottom <= bottom + 1);
    return isUnder && own.opacity === "1" ? layers : null;
  };
  const isDrawing = (element) =>
    element.matches(MEDIA) || layersOf(getComputedStyle(element))?.length !== 0 || ownText(element) !== "";
  /** The colours that can stand behind the text at one point, or null. */
  const behindAt = (element, x, y, texts) => {
    const stack = element.getRootNode().elementsFromPoint(x, y);
    const at = stack.indexOf(element);
    if (at < 0 || stack.slice(0, at).some((one) => !holds(element, one) && !holds(one, element) && isDrawing(one))) return null;
    const layers = [];
    for (const one of stack.slice(at)) {
      const own = getComputedStyle(one);
      if (one !== element && one.matches(MEDIA)) return null;
      const pseudos = ["::after", "::before"].map((pseudo) => pseudoLayers(one, pseudo, texts));
      const mine = layersOf(own);
      if (mine === null || pseudos.includes(null)) return null;
      // The nearest layer comes first here.
      layers.push(...pseudos.flatMap((all) => [...all].reverse()), ...[...mine].reverse());
      if (layers.some((stops) => stops.every((stop) => stop[3] === 1))) break;
    }
    let colours = [[255, 255, 255, 1]];
    for (const stops of layers.reverse()) {
      colours = colours.flatMap((base) => stops.map((stop) => over(stop, base)));
      if (colours.length > 64) return null;
    }
    return colours;
  };
  const judgeContrast = (element) => {
    const texts = textRects(element);
    const own = getComputedStyle(element);
    const words = ownText(element);
    if (texts.length === 0 || !/[\p{L}\p{N}]{2}/u.test(words) || own.textShadow !== "none") return -1;
    if (own.webkitTextFillColor !== own.color) return -1;
    for (let at = element; at; at = above(at)) {
      const style = getComputedStyle(at);
      if (style.opacity !== "1" || style.filter !== "none" || style.backdropFilter !== "none" || style.mixBlendMode !== "normal") return -1;
    }
    const scrolled = [];
    for (let at = above(element); at; at = above(at)) scrolled.push([at, at.scrollLeft, at.scrollTop]);
    const was = { left: scrollX, top: scrollY, behavior: "instant" };
    element.scrollIntoView({ block: "center", inline: "nearest", behavior: "instant" });
    const colour = rgba(own.color);
    const rects = textRects(element);
    let worst = 21;
    let isKnown = true;
    for (const rect of rects) {
      for (const share of [0.02, 0.25, 0.5, 0.75, 0.98]) {
        const colours = behindAt(element, rect.left + rect.width * share, (rect.top + rect.bottom) / 2, rects);
        if (!colours) isKnown = false;
        else {
          const text = colours.map((base) => light(over(colour, base)));
          const ground = colours.map(light);
          // A text as light as some place between two stops has no worst stop.
          if (colours.length > 1 && text[0] > Math.min(...ground) && text[0] < Math.max(...ground)) isKnown = false;
          ground.forEach((one, at) => {
            worst = Math.min(worst, (Math.max(one, text[at]) + 0.05) / (Math.min(one, text[at]) + 0.05));
          });
        }
      }
    }
    for (const [at, left, top] of scrolled) Object.assign(at, { scrollLeft: left, scrollTop: top });
    scrollTo(was);
    if (!isKnown) return -1;
    const size = parseFloat(own.fontSize);
    const least = size >= 24 || (size >= 18.66 && Number(own.fontWeight) >= 700) ? 3 : 4.5;
    return worst >= least ? 0 : Math.floor(worst * 100);
  };
  /** 0 when the text can be read, the ratio times 100 when it cannot, -1 when code cannot tell. */
  const contrast = (element) => {
    // What lets clicks through is still drawn, and the point must find it.
    const open = document.createElement("style");
    open.textContent = "*, ::before, ::after { pointer-events: auto !important }";
    document.head.append(open);
    const ratio = judgeContrast(element);
    open.remove();
    return ratio;
  };

  /** The windows that hold back the page behind them, without the outer or inner box of the same one. */
  const openWindows = () => {
    const MODAL = "dialog:modal, [role=dialog][aria-modal=true], [role=alertdialog][aria-modal=true]";
    const all = shown.filter((element) => element.matches(MODAL));
    const isSame = (one, two) => SIDES.every((side) => Math.abs(box(one)[side] - box(two)[side]) <= 1);
    return all.filter((one) => !all.some((outer) => outer !== one && holds(outer, one) && isSame(outer, one)));
  };
  const windows = () => {
    const open = openWindows();
    // A short question over a window, such as "Discard the changes?", is an alert and stands there rightly.
    const plain = open.filter((element) => element.getAttribute("role") !== "alertdialog");
    if (plain.length > 1) add(plain.at(-1), "twoWindows", plain.length);
    if (pageWidth > 480) return;
    for (const element of open) {
      const buttons = shown.filter((one) => one.matches("button, input[type=submit], [role=button]") && holds(element, one));
      const filled = buttons.filter((one) => fills(one) && (one.value || one.textContent).trim() !== "");
      const [main, ...others] = filled.length === 1 ? filled : buttons.filter((one) => one.matches("[type=submit]"));
      if (!main || others.length > 0) continue;
      const ends = clippers(main).map((holder) => innerBox(holder).bottom);
      const hidden = box(main).top - Math.min(innerHeight, ...ends);
      if (hidden >= 0) add(main, "lowAction", hidden);
    }
  };

  if (document.body) {
    for (const rule of [scrollBoxes, flush, barOffset, bars, longLines, narrowColumn, deadScroll, wayBack, hiddenSizes, smallFields, unload, layoutMotion, adriftHeadings, covered, stuckHidden, openMenus, edgeText, noImages, cutControls, windows]) {
      rule();
    }
  }
  return { found: [...found.values()], tapped: foldHeaders, contrast };
}
