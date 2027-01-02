(page) => {
  const {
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
  } = page;
  const NEAR = 4;
  const PANE = { width: 120, height: 60 };
  const SIDES = ["left", "right", "top", "bottom"];
  const CONTROLS = "a[href], button, input:not([type=hidden]), select, textarea, [role=button]";
  const MEDIA = "svg, img, canvas, video, picture";
  const BARS =
    "header, footer, nav, [role=banner], [role=contentinfo], [role=navigation], [role=toolbar]";
  const CONTENT_BOXES =
    "main, [role=main], article, section, aside, dialog, [role=dialog], [role=alertdialog]";
  const found = new Map();
  const note = (place, element, rule, amount) => {
    const key = `${place.part} ${place.element} ${rule}`;
    const whole = Math.max(1, Math.round(amount));
    if (whole > (found.get(key)?.amount ?? 0)) {
      found.set(key, { ...place, way: element ? way(element) : "body", rule, amount: whole });
    }
  };
  const add = (element, rule, amount) =>
    note(
      element ? places.get(element) : { part: "page", element: "screen" },
      element,
      rule,
      amount,
    );
  /** A fault of a whole part, with the way to the element that shows it. */
  const addToPart = (element, rule, amount) =>
    note({ part: places.get(element).part, element: "screen" }, element, rule, amount);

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
  const isClear = (colour) =>
    colour === "transparent" || /(^rgba\([^)]*,\s*0|\/\s*0%?)\)$/.test(colour);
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
    if (
      parseFloat(own[`border${name}Width`]) < 1 ||
      ["none", "hidden"].includes(own[`border${name}Style`])
    )
      return false;
    const colour = own[`border${name}Color`];
    return !isClear(colour) && colour !== behind(element);
  };
  const fills = (element) => {
    const own = style(element);
    return (
      own.backgroundImage !== "none" ||
      (!isClear(own.backgroundColor) && own.backgroundColor !== behind(element))
    );
  };
  const isBoxed = (element) =>
    fills(element) ||
    style(element).boxShadow !== "none" ||
    SIDES.some((side) => drawsSide(element, side));

  /** False for what a person does not see: hidden, of no size, or cut to nothing for a screen reader. */
  const seen = new Map();
  const isSeen = (element) => {
    if (!seen.has(element)) {
      const own = style(element);
      const parent = above(element);
      const isCutAway =
        own.clipPath !== "none" ||
        (own.overflowX !== "visible" &&
          own.display !== "inline" &&
          (element.clientWidth <= 1 || element.clientHeight <= 1));
      seen.set(
        element,
        isShown(element) &&
          !isCutAway &&
          (!parent || parent === document.documentElement || isSeen(parent)),
      );
    }
    return seen.get(element);
  };
  const hasArea = (rect) => rect.width > 0 && rect.height > 0;

  const reachable = everyElement.filter(
    (element) => element !== document.body && isSeen(element) && hasArea(box(element)),
  );
  const shown = reachable.filter((element) => !isUndrawn(element));
  const holds = (outer, element) => {
    for (let at = element; at; at = above(at)) if (at === outer) return true;
    return false;
  };
  /** All that a person can see of a page: its texts, its pictures and the controls that draw a box. */
  const ink = [];
  for (const element of everyElement) {
    if (
      !isSeen(element) ||
      isUndrawn(element) ||
      element.matches("script, style, noscript, option") ||
      element.closest("svg svg, svg *")
    )
      continue;
    for (const rect of textRects(element)) ink.push({ element, rect, kind: "text" });
    if (element === document.body || !hasArea(box(element))) continue;
    if (element.matches(MEDIA)) ink.push({ element, rect: box(element), kind: "media" });
    else if (element.matches(CONTROLS) && isBoxed(element))
      ink.push({ element, rect: box(element), kind: "control" });
  }

  const isParked = (element, holder) => {
    for (let at = element; at && at !== holder; at = above(at)) {
      if (
        style(at).transform !== "none" ||
        style(at).translate !== "none" ||
        ["absolute", "fixed"].includes(style(at).position)
      )
        return true;
    }
    return false;
  };
  const isPlaced = (element, outer) => {
    for (let at = element; at && at !== outer; at = above(at)) {
      if (["absolute", "fixed"].includes(style(at).position) || at.localName === "legend")
        return true;
    }
    return false;
  };

  const scrollBoxes = () => {
    for (const element of shown) {
      if (
        !["auto", "scroll"].includes(style(element).overflowY) ||
        element.scrollHeight <= element.clientHeight + 1
      )
        continue;
      // A higher box shows a part of a tall section or message, which is no row.
      if (element.clientHeight >= 200) continue;
      let holder = element;
      let rows = [];
      while (holder) {
        const inside = [...holder.children].filter(
          (child) =>
            hasArea(box(child)) && !["absolute", "fixed", "sticky"].includes(style(child).position),
        );
        const alike = inside.filter((child) => child.localName === inside[0].localName);
        if (alike.length >= 3) rows = alike;
        holder = rows.length === 0 && inside.length <= 2 ? inside.at(-1) : null;
      }
      // A block of text or a part of a page is read by scrolling through it, and is no row.
      const isText = rows[0]?.children.length === 0 && !rows[0].matches("li, tr, option, [role]");
      if (
        rows.length === 0 ||
        isText ||
        rows[0].matches("p, pre, section, article, blockquote, fieldset")
      )
        continue;
      const short = box(rows[0]).height - element.clientHeight;
      const map = element.computedStyleMap();
      const isClosed =
        element.clientHeight < 8 &&
        ["height", "max-height"].some((name) => String(map.get(name)) === "0px");
      if (short > 1 && !isClosed) add(element, "shortScroll", short);
    }
  };

  const edges = () => {
    const all = [];
    for (const owner of shown) {
      const rect = box(owner);
      if (rect.width < PANE.width || rect.height < PANE.height || owner.matches(CONTROLS)) continue;
      const own = style(owner);
      // The border of an inline element follows its letters, line by line.
      if (own.display === "inline") continue;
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
    const gaps = {
      left: rect.left - edge.at,
      right: edge.at - rect.right,
      top: rect.top - edge.at,
      bottom: edge.at - rect.bottom,
    };
    return gaps[edge.side];
  };
  const crosses = (rect, edge) =>
    edge.isUpright
      ? rect.bottom > edge.rect.top && rect.top < edge.rect.bottom
      : rect.right > edge.rect.left && rect.left < edge.rect.right;
  /** The pane on the other side of a divider of `owner` that holds the element, or null. */
  const nextDoor = (element, edge) => {
    if (!edge.isUpright) return null;
    for (let at = element; at; at = above(at)) {
      if (above(at) !== above(edge.owner) || at === edge.owner) continue;
      const rect = box(at);
      return Math.abs(
        edge.side === "right" ? rect.left - edge.rect.right : edge.rect.left - rect.right,
      ) <= 1
        ? at
        : null;
    }
    return null;
  };
  const cutsItself = (element) => {
    const own = style(element);
    return own.display !== "inline" && (own.overflowX !== "visible" || own.overflowY !== "visible");
  };
  /** The part of a text that its own box shows, such as the lines of a clamp, or null. */
  const shownPart = (element, rect) => {
    if (!cutsItself(element)) return rect;
    const inner = innerBox(element);
    const own = style(element);
    const left = Math.max(rect.left, inner.left + parseFloat(own.paddingLeft));
    const top = Math.max(rect.top, inner.top + parseFloat(own.paddingTop));
    const right = Math.min(rect.right, inner.right - parseFloat(own.paddingRight));
    const bottom = Math.min(rect.bottom, inner.bottom - parseFloat(own.paddingBottom));
    return right > left && bottom > top ? { left, top, right, bottom } : null;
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
    // Only an edge at the height of the item can be near it, so that a long column of boxes stays cheap.
    const BAND = 200;
    // A transform can make a box so high that its bands would fill the memory.
    const MOST_BANDS = 50000;
    const bandOf = (height) =>
      Math.min(MOST_BANDS, Math.max(-MOST_BANDS, Math.floor(height / BAND)));
    const bandsOf = ({ top, bottom }) => {
      const first = bandOf(top);
      return Array.from({ length: bandOf(bottom) - first + 1 }, (_, at) => first + at);
    };
    for (const edge of edges()) {
      put(owned, edge.owner, edge);
      if (!edge.isUpright) continue;
      const line = `${edge.side} ${Math.round(edge.rect[edge.side])}`;
      for (const band of bandsOf(edge.rect))
        put(besides, keyOf(above(edge.owner), `${line} ${band}`), edge);
    }
    const near = (element, bands) => {
      const all = new Set();
      for (let at = element; at; at = above(at)) {
        for (const edge of owned.get(at) ?? []) all.add(edge);
        const rect = box(at);
        for (const off of [-1, 0, 1]) {
          for (const band of bands) {
            for (const edge of besides.get(
              keyOf(above(at), `right ${Math.round(rect.left) + off} ${band}`),
            ) ?? [])
              all.add(edge);
            for (const edge of besides.get(
              keyOf(above(at), `left ${Math.round(rect.right) + off} ${band}`),
            ) ?? [])
              all.add(edge);
          }
        }
      }
      return all;
    };
    /** False when a box around the item shows only a part of it, such as a line that is scrolled half out. */
    const isWhole = ({ element, rect }) =>
      clippers(element).every((holder) => {
        const inner = innerBox(holder);
        return (
          rect.left >= inner.left - 1 &&
          rect.right <= inner.right + 1 &&
          rect.top >= inner.top - 1 &&
          rect.bottom <= inner.bottom + 1
        );
      });
    /** A control that stands on the border or fills its pane is meant so. Its text is judged, which a field holds in itself. */
    const roomInside = ({ element, rect }, edge, pane, gap) => {
      const outer = box(pane);
      const isFilling = rect.left - outer.left < NEAR && outer.right - rect.right < NEAR;
      if (gap >= 0.5 && !isFilling) return gap;
      if (!element.matches("input, textarea, select")) return NEAR;
      const side = edge.side === "left" ? "Left" : "Right";
      return (
        gap +
        parseFloat(style(element)[`padding${side}`]) +
        parseFloat(style(element)[`border${side}Width`])
      );
    };
    for (const one of ink) {
      const rect = one.kind === "text" ? shownPart(one.element, one.rect) : one.rect;
      const item = { ...one, rect };
      if (item.kind === "media" || !rect || !isWhole(item)) continue;
      for (const edge of near(item.element, bandsOf(item.rect))) {
        if (!crosses(item.rect, edge) || (item.kind === "control" && !edge.isUpright)) continue;
        let gap;
        let outer = edge.owner;
        let pane = edge.owner;
        if (holds(edge.owner, item.element)) gap = gapInside(item.rect, edge);
        else {
          pane = nextDoor(item.element, edge);
          if (!pane) continue;
          gap =
            edge.side === "right"
              ? item.rect.left - edge.rect.right
              : edge.rect.left - item.rect.right;
          outer = above(edge.owner);
        }
        if (gap < -0.5 || gap >= NEAR || isPlaced(item.element, outer)) continue;
        if (item.kind === "control") gap = roomInside(item, edge, pane, gap);
        if (gap < NEAR) add(item.element, "flush", NEAR - Math.max(gap, 0));
      }
    }
  };

  const inkOf = (outer) =>
    ink.filter(
      (item) => (item.element !== outer || item.kind === "text") && holds(outer, item.element),
    );
  const leftmost = (items) => Math.min(...items.map((item) => item.rect.left));
  const rightmost = (items) => Math.max(...items.map((item) => item.rect.right));
  const nearest = (mine, theirs) =>
    Math.min(...mine.flatMap((one) => theirs.map((other) => Math.abs(one - other))));
  const barOffset = () => {
    for (const bar of shown) {
      if (
        !bar.matches(
          "[role=tablist], [role=toolbar], main nav, main header, [role=main] nav, [role=main] header",
        )
      )
        continue;
      const rect = box(bar);
      if (rect.width < 200 || rect.height > 96) continue;
      let outer = bar;
      while (above(outer) && !outer.nextElementSibling && above(outer).children.length === 1)
        outer = above(outer);
      const frame = outer.nextElementSibling;
      if (!frame || !isSeen(frame)) continue;
      const below = box(frame);
      const gap = below.top - box(outer).bottom;
      const isFramed = (drawsSide(frame, "left") && drawsSide(frame, "right")) || fills(frame);
      // A background from edge to edge is the page itself, and has no edge to line up with.
      const isEdgeToEdge = below.width >= pageWidth - 1 && !drawsSide(frame, "left");
      if (
        !isFramed ||
        isEdgeToEdge ||
        gap < -1 ||
        gap > 32 ||
        below.width < 200 ||
        below.height < PANE.height
      )
        continue;
      const own = ink.filter((item) => holds(bar, item.element));
      const controls = [...bar.querySelectorAll(CONTROLS)].filter(
        (element) => isSeen(element) && hasArea(box(element)),
      );
      const starts = [...own, ...controls.map((element) => ({ rect: box(element) }))];
      const inside = inkOf(frame);
      if (starts.length === 0 || inside.length === 0) continue;
      const left = leftmost(starts);
      const right = rightmost(starts);
      const isCentred =
        left - rect.left > 8 && Math.abs(left - rect.left - (rect.right - right)) <= NEAR;
      const texts = own.filter((item) => item.kind === "text");
      const lefts = texts.length ? [left, leftmost(texts)] : [left];
      const rights = texts.length ? [right, rightmost(texts)] : [right];
      if (fills(bar)) {
        lefts.push(rect.left);
        rights.push(rect.right);
      }
      const framing = style(frame);
      const isTurned = style(bar).direction === "rtl";
      const theirLefts = [below.left, below.left + parseFloat(framing.borderLeftWidth)];
      const theirRights = [below.right, below.right - parseFloat(framing.borderRightWidth)];
      // A bar can line up with either end of the box. Its content counts at the end where reading starts.
      if (isTurned) theirRights.push(rightmost(inside));
      else theirLefts.push(leftmost(inside));
      const off = Math.min(nearest(lefts, theirLefts), nearest(rights, theirRights));
      const lead = isTurned ? rect.right - right : left - rect.left;
      if (!isCentred && lead <= 64 && off > NEAR) add(bar, "barOffset", off);
    }
  };

  /** An icon sits inside its button, and either edge can be the one that lines up. */
  const withControl = (item, bar) => {
    const control = item.element.closest(CONTROLS);
    return control && control !== bar && holds(bar, control)
      ? [item.rect, box(control)]
      : [item.rect];
  };
  /** Whether the bar pushes its first and its last item to its two ends, or gives its two sides another room. */
  const isSpread = (bar, first, last) => {
    let row = first;
    while (!holds(row, last)) row = above(row);
    for (let at = row; at && holds(bar, at); at = above(at)) {
      const own = style(at);
      if (Math.abs(parseFloat(own.paddingLeft) - parseFloat(own.paddingRight)) > NEAR) return true;
    }
    const own = style(row);
    if (own.display.includes("grid") || own.textAlign === "center") return true;
    if (own.display.includes("flex") && /space-|center|end/.test(own.justifyContent)) return true;
    return [...row.children].some((item) => {
      const its = style(item);
      const map = item.computedStyleMap();
      const isPushed = ["margin-left", "margin-right"].some(
        (name) => String(map.get(name)) === "auto",
      );
      return (
        isPushed || Number(its.flexGrow) > 0 || its.float === "right" || its.position === "absolute"
      );
    });
  };
  const bars = () => {
    const all = shown.filter((element) => element.matches(BARS) && box(element).height <= 96);
    for (const bar of all) {
      const rect = box(bar);
      const inner = bar.clientHeight;
      for (const control of bar.querySelectorAll(CONTROLS)) {
        if (!isSeen(control) || !hasArea(box(control))) continue;
        const isMarked = control.matches(
          "[aria-current], [aria-pressed=true], [aria-selected=true], [aria-expanded=true]",
        );
        const picture = control.querySelector("img");
        const isAvatar = picture && box(picture).width >= box(control).width * 0.6;
        const isIconOnly =
          control.querySelector("svg, img, i") &&
          !inkOf(control).some((item) => item.kind === "text");
        const own = style(control);
        const hasFill = !isClear(own.backgroundColor) && own.backgroundColor !== behind(control);
        const hasRing = SIDES.every((side) => drawsSide(control, side));
        // A bar in the content, such as a page head, a pager or a card footer, is no bar of the page.
        const isPageBar = rect.width >= pageWidth * 0.8 && !above(bar)?.closest(CONTENT_BOXES);
        // A button of a footer or a bottom bar, such as send or add, is often drawn as a box.
        const isTopBar =
          isPageBar && !bar.closest("footer, [role=contentinfo]") && rect.top < innerHeight / 2;
        if (isTopBar && isIconOnly && !isMarked && !isAvatar && (hasFill || hasRing))
          add(control, "boxedIcon", 1);
        const height = box(control).height;
        if (
          isPageBar &&
          !isMarked &&
          (hasFill || hasRing) &&
          height > inner * 0.8 &&
          height < inner - 0.5
        ) {
          add(control, "crampedBar", (height * 100) / inner);
        }
      }
      if (rect.left > 0.5 || rect.right < pageWidth - 0.5 || bar.scrollWidth > bar.clientWidth + 1)
        continue;
      const items = inkOf(bar);
      if (
        items.length === 0 ||
        items.some((item) => item.rect.left < -0.5 || item.rect.right > pageWidth + 0.5)
      )
        continue;
      const first = items.reduce((one, item) => (item.rect.left < one.rect.left ? item : one));
      const last = items.reduce((one, item) => (item.rect.right > one.rect.right ? item : one));
      const lasts = withControl(last, bar);
      const isRow = first.rect.bottom > last.rect.top && first.rect.top < last.rect.bottom;
      if (!isRow || (last.kind === "text" && lasts.length === 1)) continue;
      const lefts = withControl(first, bar).map((one) => one.left);
      const rights = lasts.map((one) => pageWidth - one.right);
      const pairs = lefts.flatMap((left) => rights.map((right) => [left, right]));
      const [left, right] = pairs.reduce((one, pair) =>
        Math.abs(pair[0] - pair[1]) < Math.abs(one[0] - one[1]) ? pair : one,
      );
      const uneven = Math.abs(left - right);
      if (left <= 64 && right <= 64 && uneven > NEAR && isSpread(bar, first.element, last.element))
        add(bar, "gutter", uneven);
    }
  };

  /** The text of an element without what is hidden, such as a folded list. */
  const drawnText = (element) => {
    const walker = document.createTreeWalker(element, NodeFilter.SHOW_TEXT);
    const range = document.createRange();
    let words = "";
    while (walker.nextNode()) {
      range.selectNodeContents(walker.currentNode);
      if (range.getClientRects().length > 0) words += walker.currentNode.data;
    }
    return words;
  };
  const longLines = () => {
    if (pageWidth < 1440) return;
    for (const element of shown) {
      if (
        !element.matches("p, li, dd, blockquote, figcaption") ||
        element.closest("pre, code, table")
      )
        continue;
      if (!ownText(element)) continue;
      const range = document.createRange();
      range.selectNodeContents(element);
      const lines = new Map();
      for (const rect of [...range.getClientRects()].filter(hasArea)) {
        const middle = Math.round((rect.top + rect.bottom) / 2 / 8);
        const line = lines.get(middle) ?? { left: rect.left, right: rect.right };
        lines.set(middle, {
          left: Math.min(line.left, rect.left),
          right: Math.max(line.right, rect.right),
        });
      }
      const widths = [...lines.values()].map((line) => line.right - line.left);
      const total = widths.reduce((sum, width) => sum + width, 0);
      const longest = Math.max(0, ...widths);
      const letters = drawnText(element).replace(/\s+/g, " ").trim().length;
      // The amount is the column, so another word in the text changes nothing.
      if (total > 0 && letters > 180 && (letters * longest) / total > 100)
        addToPart(element, "stretched", box(element).width);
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
    while (
      above(at) &&
      at !== document.body &&
      (/^(inline|contents)/.test(style(at).display) || isAside(at))
    )
      at = above(at);
    return box(at);
  };
  const isOfTheFrame = (element) => {
    for (let at = element; at; at = above(at)) {
      if (
        at.matches("header, footer, [role=banner], [role=contentinfo]") ||
        style(at).position === "fixed"
      )
        return true;
    }
    return false;
  };
  const narrowColumn = () => {
    if (pageWidth < 1280 || document.documentElement.scrollHeight <= innerHeight * 1.5) return;
    const columns = ink
      .filter((item) => !isOfTheFrame(item.element))
      .map((item) => columnOf(item.element));
    if (columns.length === 0) return;
    const width =
      Math.max(...columns.map((one) => one.right)) - Math.min(...columns.map((one) => one.left));
    if (width <= 480) add(null, "narrow", pageWidth - width);
  };

  /** A box of the screen's height, set by a style and not stretched past that by its content. */
  const isScreenHigh = (element) => {
    const { height } = box(element);
    if (height < innerHeight - 0.5 || element.scrollHeight > element.clientHeight + 1) return false;
    const own = style(element);
    if (
      own.position === "sticky" &&
      box(element).bottom + scrollY < document.documentElement.scrollHeight - 0.5
    )
      return false;
    const edges = ["paddingTop", "paddingBottom", "borderTopWidth", "borderBottomWidth"];
    const inner =
      own.boxSizing === "border-box"
        ? height
        : edges.reduce((left, name) => left - parseFloat(own[name]), height);
    const map = element.computedStyleMap();
    // Its height is the one that is set, and no content has stretched it past that.
    return ["height", "min-height"]
      .map((name) => String(map.get(name)))
      .some(
        (set) =>
          !["auto", "0px"].includes(set) &&
          inner <= (set.endsWith("px") ? parseFloat(set) : innerHeight) + 1,
      );
  };

  const deadScroll = () => {
    const root = document.documentElement;
    const extra = root.scrollHeight - innerHeight;
    const isHeld = [root, document.body].some((element) => style(element).overflowY === "hidden");
    if (extra < 1 || extra > 64 || isHeld) return;
    // A page of its own height can end below the fold by its end padding. The fault is a box of the screen's height with more above or below it.
    // A sticky side bar of that height pushes nothing down when the content beside it ends lower.
    const isBarRoom = (element) => {
      const rect = box(element);
      return (
        style(element).position === "fixed" &&
        rect.bottom >= innerHeight - 1 &&
        rect.height >= extra &&
        rect.height < innerHeight / 2 &&
        rect.width >= pageWidth * 0.9
      );
    };
    if (!everyElement.some(isScreenHigh) || shown.some(isBarRoom)) return;
    const isPast = (rect) => rect.bottom + scrollY > innerHeight + 0.5;
    const hasContent =
      ink.some((item) => isPast(item.rect)) ||
      shown.some(
        (element) =>
          isPast(box(element)) && box(element).height < innerHeight / 2 && isBoxed(element),
      );
    if (!hasContent) add(null, "deadScroll", extra);
  };

  const NOTICES =
    "[role=alert], [role=status], [aria-label*=cookie i], [aria-label*=consent i], [class*=cookie-banner i], [class*=cookie-consent i], [id*=cookie-banner i], [id*=cookie-consent i]";
  const wayBack = () => {
    const isHashed = location.hash.startsWith("#/");
    const pathOf = (url) =>
      (isHashed ? url.hash.slice(1).split("?")[0] : url.pathname).replace(/(?!^)\/$/, "");
    const steps = pathOf(location).split("/").filter(Boolean);
    const isId =
      /^(\d+|[0-9a-f]{24}|[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12})$/i;
    if (steps.length === 0 || !isId.test(steps.at(-1))) return;
    const above = steps.slice(0, -1).map((_, at) => `/${steps.slice(0, at + 1).join("/")}`);
    const parent = steps.at(-2) ?? "";
    const kind = parent.replace(/s$/, "").toLowerCase();
    // The list of `/product/12` is often at `/products`.
    const forms = [
      `${parent}s`,
      `${parent}es`,
      parent.replace(/y$/, "ies"),
      parent.replace(/s$/, ""),
    ];
    const lists = above.length
      ? [...above, ...forms.map((form) => above.at(-1).slice(0, -parent.length) + form)]
      : ["/"];
    const leadsToList = (element) => {
      if (!element.matches("a[href]")) return false;
      const url = new URL(element.getAttribute("href"), location.href);
      const isSamePage =
        !isHashed || (url.pathname === location.pathname && url.hash.startsWith("#/"));
      return url.origin === location.origin && isSamePage && lists.includes(pathOf(url));
    };
    // "Back to top" moves on the same page, and "Cancel order" does a thing to the item.
    const isBackName = (name) => {
      const namesItem = name
        .toLowerCase()
        .split(/\W+/)
        .some((word) => kind !== "" && word.replace(/s$/, "") === kind);
      return (
        /\bback\b(?!\s+to\s+(the\s+)?top\b)|\bclose\b/i.test(name) ||
        (/\bcancel\b/i.test(name) && !namesItem)
      );
    };
    const leads = (element) => {
      if (leadsToList(element)) return true;
      if (element.closest(NOTICES)) return false;
      if (element.matches("dialog *, [role=dialog] *, [aria-label*=breadcrumb i] a, a[rel~=up]"))
        return true;
      return isBackName(
        `${element.getAttribute("aria-label") ?? ""} ${element.getAttribute("title") ?? ""} ${element.textContent}`,
      );
    };
    if (
      !reachable.some(
        (element) => element.matches("a[href], button, [role=button]") && leads(element),
      )
    )
      add(null, "noWayBack", 1);
  };

  /** A password beside a name or an e-mail address: the page asks who the person is. A key or the password of a file has none. */
  const signIn = () => {
    const isName = (field) => {
      const told = ["type", "name", "id", "autocomplete", "aria-label", "placeholder"];
      const labels = [...(field.labels ?? [])].map((label) => label.textContent);
      const words = [...told.map((name) => field.getAttribute(name)), ...labels].join(" ");
      return field.type !== "password" && /e-?mail|user|login/i.test(words);
    };
    const fields = shown.filter((element) => element.matches("input"));
    const passwords = fields.filter((field) =>
      field.matches("[type=password]:not([autocomplete~=new-password])"),
    );
    if (passwords.some(({ form }) => fields.some((field) => field.form === form && isName(field))))
      add(null, "signInPage", 1);
  };

  const hiddenSizes = () => {
    for (const element of everyElement) {
      const own = style(element);
      if (own.contentVisibility !== "auto" || element.getClientRects().length === 0) continue;
      const map = element.computedStyleMap();
      const isOpen = (name) => ["auto", "0px"].includes(String(map.get(name)));
      // Chrome tells `auto none` when no size is given: the size of the last drawing, and none before the first.
      if (
        /^(auto )?none$/.test(own.containIntrinsicHeight) &&
        isOpen("height") &&
        isOpen("min-height") &&
        own.aspectRatio === "auto"
      ) {
        add(element, "hiddenSize", 1);
      }
    }
  };

  const smallFields = () => {
    // The breakpoint from which a page is no phone page.
    if (pageWidth >= 768) return;
    const UNTYPED = [
      "checkbox",
      "radio",
      "range",
      "button",
      "submit",
      "reset",
      "file",
      "color",
      "image",
      "hidden",
    ];
    for (const element of shown) {
      if (
        !element.matches("input, select, textarea") ||
        UNTYPED.includes(element.type) ||
        element.disabled
      )
        continue;
      const size = parseFloat(style(element).fontSize);
      if (size < 16) add(element, "smallField", 16 - size);
    }
  };

  const unload = () => {
    const kept = window[Symbol.for("hard-eng")];
    if (kept?.unload || document.body.hasAttribute("onunload")) add(null, "unload", 1);
  };

  /** The scripts of the page's own site in 1000 bytes. A server for development sends whole libraries, so it tells nothing. */
  const scriptWeight = () => {
    const DEVELOPMENT =
      /\/@vite\/client$|\/node_modules\/\.vite\/|\/static\/js\/bundle\.js$|\/_next\/(static\/development\/|.*(hmr-client|%5Bturbopack%5D|webpack\.js))/;
    const sizes = new Map();
    for (const { name, decodedBodySize } of performance.getEntriesByType("resource")) {
      const url = new URL(name);
      if (DEVELOPMENT.test(url.pathname)) return;
      if (url.origin === location.origin && /\.m?js$/.test(url.pathname))
        sizes.set(name, Math.max(sizes.get(name) ?? 0, decodedBodySize));
    }
    const isUsed = (name) =>
      ![...document.querySelectorAll("link[rel=prefetch]")].some((one) => one.href === name);
    const weight = [...sizes].reduce((sum, [name, size]) => sum + (isUsed(name) ? size : 0), 0);
    if (weight >= 1000) add(null, "scriptWeight", Math.round(weight / 1000));
  };

  /** Key frames that animate a size or a place. A panel that opens may animate its height, a progress bar its width. */
  const layoutMotion = () => {
    const LAYOUT_NAMES =
      /^(min-|max-)?(width|height|block-size|inline-size)$|^(top|right|bottom|left)$|^(inset|margin|padding)/;
    const HEIGHTS = /height|block-size/;
    const sheets = new Map();
    const framesOf = (root) => {
      if (sheets.has(root)) return sheets.get(root);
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
        if (
          at.id &&
          at.getRootNode().querySelector(`[aria-expanded][aria-controls~="${CSS.escape(at.id)}"]`)
        )
          return true;
      }
      return false;
    };
    const animatesLayout = (element, { animationName, animationDuration }) => {
      if (animationName === "none" || element.getClientRects().length === 0) return false;
      if (element.closest("progress, [role=progressbar]")) return false;
      const durations = animationDuration.split(", ").map(parseFloat);
      const rules = framesOf(element.getRootNode());
      const moved = animationName
        .split(", ")
        .flatMap((name, at) =>
          (durations[at % durations.length] ?? 0) > 0.05 ? (rules.get(name) ?? []) : [],
        )
        .filter((name) => LAYOUT_NAMES.test(name));
      return moved.length > 0 && !(moved.every((name) => HEIGHTS.test(name)) && opens(element));
    };
    for (const element of everyElement) {
      // A shimmer is often drawn by a pseudo element.
      const pseudos = ["::before", "::after"].map((pseudo) => getComputedStyle(element, pseudo));
      const drawn = [
        style(element),
        ...pseudos.filter(
          (own) => !["none", "normal"].includes(own.content) && own.display !== "none",
        ),
      ];
      if (drawn.some((own) => animatesLayout(element, own))) add(element, "layoutMotion", 1);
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
    for (
      let at = above(element);
      at && at !== document.body && at !== document.documentElement;
      at = above(at)
    ) {
      const own = style(at);
      const isHolder = own.transform !== "none" || own.filter !== "none";
      if (
        !isHolder &&
        (position === "fixed" || (position === "absolute" && own.position === "static"))
      )
        continue;
      position = own.position;
      if (own.display !== "inline" && (own.overflowX !== "visible" || own.overflowY !== "visible"))
        all.push(at);
    }
    return all;
  };
  const scrollsAny = (element) =>
    [style(element).overflowX, style(element).overflowY].some((value) =>
      ["auto", "scroll"].includes(value),
    );
  const referred = new Set(
    everyElement.flatMap((element) =>
      ["aria-controls", "aria-describedby"].flatMap((name) =>
        (element.getAttribute(name) ?? "").split(" ").filter(Boolean),
      ),
    ),
  );
  const TEXT_GROUPS = "p, ul, ol, dl, table, pre, blockquote";
  const POPUPS =
    "dialog, [role=dialog], [role=alertdialog], [role=menu], [role=listbox], [role=tooltip], [role=status], [role=alert], [popover], [aria-modal=true]";
  const allText = (element) => [element, ...element.querySelectorAll("*")].flatMap(textRects);

  /** A heading belongs to what follows it, so more room below it than above it groups it wrong. */
  const adriftHeadings = () => {
    const isInFlow = (element) =>
      isSeen(element) &&
      hasArea(box(element)) &&
      !["absolute", "fixed"].includes(style(element).position);
    const sibling = (element, side) => {
      let at = element[side];
      while (at && !isInFlow(at)) at = at[side];
      return at;
    };
    const before = (element) => {
      for (let at = element; at && !at.matches("body, main"); at = above(at)) {
        let found = sibling(at, "previousElementSibling");
        if (found) {
          while (!found.matches(TEXT_GROUPS) && !isBoxed(found) && found.lastElementChild)
            found = found.lastElementChild;
          return found;
        }
        if (above(at) && above(at) !== document.body && isBoxed(above(at))) return null;
      }
      return null;
    };
    const edges = (element) => {
      const rects =
        element.localName === "table" || isBoxed(element) ? [box(element)] : allText(element);
      return {
        top: Math.min(...rects.map((one) => one.top)),
        bottom: Math.max(...rects.map((one) => one.bottom)),
      };
    };
    for (const heading of shown) {
      if (!heading.matches("h2, h3, h4, h5, h6") || isBoxed(heading)) continue;
      const previous = before(heading);
      const next = sibling(heading, "nextElementSibling");
      if (
        !previous ||
        !next ||
        !previous.matches(TEXT_GROUPS) ||
        !next.matches(TEXT_GROUPS) ||
        isBoxed(previous)
      )
        continue;
      // A short line above a heading is its eyebrow or breadcrumb, not the group before it.
      if (box(previous).height < 40 || previous.textContent.trim().length < 40) continue;
      if (box(previous).bottom > box(heading).top + 4 || box(heading).bottom > box(next).top + 4)
        continue;
      const own = edges(heading);
      const upper = own.top - edges(previous).bottom;
      const lower = edges(next).top - own.bottom;
      if (upper >= -4 && lower - upper >= 8 && lower >= upper * 1.5)
        add(heading, "headingAdrift", lower - upper);
    }
  };

  const isOpaque = (colour) =>
    !isClear(colour) && !/(rgba\([^)]*,\s*0?\.\d+|\/\s*(0?\.\d+|\d\d?%))\)$/.test(colour);
  /** A positioned box with a control or several lines is a popup that a person opened, not a fault. */
  const isPanel = (element) =>
    element.querySelector(CONTROLS) !== null || allText(element).length > 1;
  const FRAME_BARS =
    "nav, header, footer, [role=navigation], [role=banner], [role=contentinfo], [role=toolbar], [role=tablist]";
  /** A bar of the frame that stays in its place over the page. A notice that a person closes is none. */
  const isFixedBar = (layer) => {
    const rect = layer.getBoundingClientRect();
    const isBar = layer.matches(FRAME_BARS) || layer.querySelector(FRAME_BARS) !== null;
    return (
      isBar &&
      style(layer).position === "fixed" &&
      rect.width >= innerWidth * 0.9 &&
      rect.height < innerHeight / 2 &&
      isOpaque(style(layer).backgroundColor)
    );
  };
  const canScroll = (element) => {
    for (
      let at = above(element);
      at && at !== document.body && at !== document.documentElement;
      at = above(at)
    ) {
      if (/auto|scroll/.test(style(at).overflowY) && at.scrollHeight > at.clientHeight + 1)
        return true;
    }
    return false;
  };
  const isRound = (element) => {
    const radius = style(element).borderTopLeftRadius;
    const rect = box(element);
    return (
      parseFloat(radius) >= (radius.endsWith("%") ? 50 : Math.min(rect.width, rect.height) / 2 - 1)
    );
  };
  /** Round pictures of one size in a row, such as faces of a team, overlap by design. */
  const isStack = (element, layer) => {
    let at = element;
    while (at && above(at) !== above(layer)) at = above(at);
    return (
      Boolean(at) &&
      isRound(at) &&
      isRound(layer) &&
      Math.abs(box(at).width - box(layer).width) <= 1
    );
  };
  /** The side of a card that an element is on, or null. */
  const faceOf = (element) => {
    for (let at = element; at; at = above(at))
      if (style(at).backfaceVisibility === "hidden") return at;
    return null;
  };
  /** Another face of a card, or the same text in the same place, as of stars that are half filled. */
  const isMeantOnTop = (element, top) => {
    const [face, other] = [faceOf(element), faceOf(top)];
    if (face && other && face !== other) return true;
    return isSameText(element, top);
  };
  /** True when both show the same text from the same point. */
  const isSameText = (one, two) => {
    const [first, other] = [textRects(one)[0], textRects(two)[0]];
    return (
      ownText(one) === ownText(two) &&
      Boolean(first && other) &&
      Math.abs(first.left - other.left) <= 1 &&
      Math.abs(first.top - other.top) <= 1
    );
  };
  const holdsPoint = (rect, x, y) =>
    x > rect.left && x < rect.right && y > rect.top && y < rect.bottom;
  const covered = () => {
    const isModal = (element) =>
      element.matches("dialog:modal, [aria-modal=true]") && isOpenWindow(element);
    if (shown.some(isModal)) return;
    const was = { left: scrollX, top: scrollY, behavior: "instant" };
    const moved = new Map();
    const done = new Set();
    for (const { element, kind } of ink) {
      // A label that lets clicks through is never what the point hits, though it is on top.
      if (
        kind !== "text" ||
        done.has(element) ||
        style(element).pointerEvents === "none" ||
        element.closest(`[aria-hidden=true], [inert], ${POPUPS}`)
      )
        continue;
      done.add(element);
      const holders = cutsItself(element) ? [element, ...clippers(element)] : clippers(element);
      const scrollers = holders.filter(
        (holder) =>
          /auto|scroll/.test(style(holder).overflowY) &&
          holder.scrollHeight > holder.clientHeight + 1,
      );
      // The rects are read once, and again only after a scroll: a long text has thousands of lines.
      let rects = textRects(element);
      const scrollWindow = (middle) => {
        scrollTo({ left: was.left, top: middle + scrollY - innerHeight / 2, behavior: "instant" });
        rects = textRects(element);
      };
      const isOutOfView = ({ top, bottom }) => {
        const middle = (top + bottom) / 2;
        const isPast = (holder) =>
          middle <= holder.getBoundingClientRect().top ||
          middle >= holder.getBoundingClientRect().bottom - 1;
        return middle < 0 || middle >= innerHeight || scrollers.some(isPast);
      };
      /** Scrolls the boxes around the text, and then the page, so that the line can be seen. */
      const bring = (line) => {
        for (const holder of scrollers) {
          if (!moved.has(holder)) moved.set(holder, holder.scrollTop);
          holder.scrollTop +=
            rects[line].top - holder.getBoundingClientRect().top - holder.clientHeight / 2;
          rects = textRects(element);
        }
        const middle = (rects[line].top + rects[line].bottom) / 2;
        if (middle < 0 || middle >= innerHeight) scrollWindow(rects[line].top);
      };
      for (let line = 0; line < rects.length; line += 1) {
        for (const share of [0.1, 0.3, 0.5, 0.7, 0.9]) {
          if (!rects[line] || rects[line].width < 8) continue;
          if (isOutOfView(rects[line])) bring(line);
          const rect = rects[line];
          const x = rect.left + rect.width * share;
          const y = (rect.top + rect.bottom) / 2;
          const isCutAway = holders.some((holder) => {
            const inner = holder.getBoundingClientRect();
            return (
              x <= inner.left || x >= inner.right - 1 || y <= inner.top || y >= inner.bottom - 1
            );
          });
          if (isCutAway) continue;
          const top = element.getRootNode().elementFromPoint(x, y);
          if (!top || holds(top, element) || holds(element, top)) continue;
          const layers = [];
          for (let at = top; at && !holds(at, element); at = above(at)) layers.push(at);
          const bar = layers.find(isFixedBar);
          if (bar && !canScroll(element)) {
            // The first or last line of the page can be one that no scroll brings out from under the bar.
            scrollWindow(y);
            const again = rects[line];
            const hit =
              again &&
              element
                .getRootNode()
                .elementFromPoint(again.left + again.width * share, (again.top + again.bottom) / 2);
            if (hit && holds(bar, hit)) add(element, "covered", 1);
            continue;
          }
          const isExempt = layers.some((layer) => {
            const { position, opacity } = style(layer);
            if (
              layer.matches(POPUPS) ||
              position === "fixed" ||
              position === "sticky" ||
              Number(opacity) < 0.9
            )
              return true;
            return position === "absolute" && isPanel(layer);
          });
          if (isExempt || isStack(element, layers.at(-1)) || isMeantOnTop(element, top)) continue;
          // A link that covers its card with a pseudo element paints nothing at a point outside its own box.
          const isPainted =
            layers.some(
              (layer) =>
                holdsPoint(layer.getBoundingClientRect(), x, y) &&
                (layer.matches("img, video, canvas") || isOpaque(style(layer).backgroundColor)),
            ) || textRects(top).some((one) => holdsPoint(one, x, y));
          if (isPainted) add(element, "covered", 1);
        }
      }
    }
    for (const [holder, place] of moved) holder.scrollTop = place;
    scrollTo(was);
  };

  /** A fade-in that never ran leaves text see-through on the first screen. */
  /** A part that fades in as it is scrolled to can wait until it stands this far above the fold. */
  const ENTERS = 100;
  const stuckHidden = () => {
    const main = document.querySelector("main, [role=main]");
    for (const element of everyElement) {
      const own = style(element);
      if (
        own.opacity !== "0" ||
        !["static", "relative"].includes(own.position) ||
        (main && !holds(main, element))
      )
        continue;
      const rect = box(element);
      if (
        rect.width < 100 ||
        rect.height === 0 ||
        rect.top < 0 ||
        rect.bottom > innerHeight - ENTERS
      )
        continue;
      const parent = above(element);
      if (!parent || (parent !== document.body && !isSeen(parent))) continue;
      if (
        element.closest(`[aria-hidden=true], [inert], [role=tabpanel], ${POPUPS}`) ||
        referred.has(element.id)
      )
        continue;
      if (
        element.matches(CONTROLS) ||
        element.querySelector(CONTROLS) ||
        element.textContent.trim().length < 80
      )
        continue;
      const isStacked = [...parent.children].some((other) => {
        if (other === element || !isSeen(other)) return false;
        const its = box(other);
        return (
          its.left < rect.right &&
          its.right > rect.left &&
          its.top < rect.bottom &&
          its.bottom > rect.top
        );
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
        return Math.max(
          rect.bottom - inner.bottom,
          inner.top - rect.top,
          rect.right - inner.right,
          inner.left - rect.left,
        );
      };
      let cut = 0;
      if (position === "fixed")
        cut = cutBy({ left: 0, top: 0, right: pageWidth, bottom: innerHeight });
      else {
        for (const holder of clippers(menu)) {
          if (scrollsAny(holder)) break;
          cut = Math.max(cut, cutBy(innerBox(holder)));
        }
      }
      if (cut > 4) add(menu, "menuCut", cut);
    }
  };

  /** A bar that belongs on the screen, at its edge, and stands past it. Past the bottom: fixed, or the last part of a page that scrolls by no more than it; one that does not stay on the screen is such a bar only as the navigation of a shell sized to the screen. Past the top: fixed or sticky. */
  const barCut = () => {
    // The breakpoint from which a page is no phone page.
    if (pageWidth >= 768) return;
    const NAVIGATION = "nav, [role=navigation], [role=tablist], [role=toolbar]";
    const BARS = `${NAVIGATION}, footer, [role=contentinfo]`;
    const scrolls = document.documentElement.scrollHeight - innerHeight;
    const isOfShell = (element) => {
      if (!element.matches(NAVIGATION)) return false;
      const most = innerHeight + box(element).height;
      for (let at = above(element); at && at !== document.documentElement; at = above(at))
        if (box(at).height <= most && isScreenHigh(at)) return true;
      return false;
    };
    for (const element of shown) {
      const rect = box(element);
      const own = style(element);
      const isFixed = own.position === "fixed";
      if (
        (!isFixed && !element.matches(BARS)) ||
        rect.width < pageWidth * 0.9 ||
        rect.height > innerHeight / 4 ||
        rect.top + (isFixed ? 0 : scrollY) >= innerHeight
      )
        continue;
      const over = Math.round(rect.bottom + (isFixed ? 0 : scrollY) - innerHeight);
      const isEnd =
        isFixed || (over >= scrolls - 1 && rect.bottom + scrollY >= innerHeight + scrolls - 1);
      const isSticky = own.position === "sticky";
      const stays = isFixed || isSticky || isOfShell(element);
      const isCut = (past, whole) => past > 4 && past < whole;
      const cuts = [];
      if (isCut(over, rect.height) && isEnd && stays) cuts.push(over);
      const top = Math.round(-rect.top - (isFixed ? 0 : scrollY));
      if (isCut(top, rect.height) && (isFixed || isSticky)) cuts.push(top);
      if (cuts.length > 0) add(element, "barCut", Math.max(...cuts));
    }
  };

  const edgeText = () => {
    for (const { element, rect, kind } of ink) {
      const isAtEdge =
        (rect.left > -0.5 && rect.left < 1.5) ||
        (rect.right > pageWidth - 1.5 && rect.right < pageWidth + 0.5);
      if (kind !== "text" || !isAtEdge) continue;
      const block =
        element.closest("p, li, h1, h2, h3, h4, h5, h6, td, dd, blockquote, figcaption, label") ??
        element;
      if (block.textContent.trim().length < 40) continue;
      let isMoved = false;
      for (let at = element; at && at !== document.body; at = above(at)) {
        const own = style(at);
        if (
          own.transform !== "none" ||
          (own.overflowX !== "visible" && at.scrollWidth > at.clientWidth + 1)
        )
          isMoved = true;
      }
      if (!isMoved) add(element, "edgeText", 1);
    }
  };

  /** An image that failed to load is a failed request. One with no source asks for nothing. */
  const noImages = () => {
    for (const element of shown) {
      if (
        element.localName !== "img" ||
        element.hasAttribute("src") ||
        element.getAttribute("srcset")
      )
        continue;
      // A lazy loader keeps the address in a data attribute until the image comes near the screen.
      const isAddress = (value) =>
        /^\s*(https?:|data:|blob:|\.{0,2}\/)|\.(avif|gif|jpe?g|png|svg|webp)\b/i.test(value);
      if (
        element.dataset.src ||
        element.dataset.srcset ||
        Object.values(element.dataset).some(isAddress)
      )
        continue;
      if (!element.closest("picture")?.querySelector("source[srcset]")) add(element, "noImage", 1);
    }
  };

  /** A button near the box that shows the rest of it. */
  const opensMore = (holder, control) =>
    (holder.nextElementSibling?.matches("button, [role=button]") ?? false) ||
    [holder, holder.parentElement].some(
      (around) =>
        around &&
        [...around.querySelectorAll("a, button, [role=button]")].some(
          (one) =>
            one !== control &&
            (one.hasAttribute("aria-expanded") ||
              /\b(more|show|expand|all)\b/i.test(one.textContent)),
        ),
    );

  const cutControls = () => {
    for (const control of shown) {
      if (!control.matches(CONTROLS) || (control.localName === "a" && control.querySelector(MEDIA)))
        continue;
      if (control.closest(`[aria-hidden=true], [inert], details, ${POPUPS}`)) continue;
      // A strip that moves without end shows each of its items in its turn.
      if ([...moving].some((strip) => holds(strip, control))) continue;
      const rect = box(control);
      for (const holder of clippers(control)) {
        if (scrollsAny(holder)) break;
        if (style(holder).overflowY === "visible") continue;
        const inner = innerBox(holder);
        const cut = Math.max(rect.bottom - inner.bottom, inner.top - rect.top);
        if (cut < 8) continue;
        const isClamped = style(holder).webkitLineClamp !== "none";
        // A panel that is parked outside its box is closed, not cut.
        const isMeant =
          isClamped ||
          (cut >= rect.height && isParked(control, holder)) ||
          referred.has(holder.id) ||
          opensMore(holder, control);
        if (holder.clientHeight > 40 && !isMeant) add(control, "controlCut", cut);
        break;
      }
    }
  };

  /** Whether a click on the element does something, or null when only the script of the page knows. Nothing is clicked, because a click can write to the server. */
  const hearsClick = (element, holder) => {
    const HANDLERS = ["onclick", "onmousedown", "onpointerdown", "$$click", "__click"];
    const PROPS = ["onClick", "onMouseDown", "onPointerDown", "onClickCapture"];
    const kept = window[Symbol.for("hard-eng")];
    const own = (at, start) => Object.keys(at).find((name) => name.startsWith(start));
    const isOfReact = Boolean(own(element, "__reactProps$"));
    for (let at = element; at; at = above(at)) {
      const props = at[own(at, "__reactProps$")] ?? {};
      if (PROPS.some((name) => props[name]) || HANDLERS.some((name) => at[name])) return true;
      const isRoot = own(at, "__reactContainer$") || !holds(holder, at);
      if (kept?.clicked.has(at) && !(isRoot && isOfReact)) return isRoot ? null : true;
    }
    return kept?.isClicked && !isOfReact ? null : false;
  };
  /** A section that folds away and whose heading does not open it. */
  const foldHeaders = () => {
    const HEADINGS = "h1, h2, h3, h4, h5, h6, [role=heading]";
    for (const control of shown) {
      if (
        !control.matches(
          "button[aria-expanded]:not([aria-haspopup]), [role=button][aria-expanded]:not([aria-haspopup])",
        )
      )
        continue;
      const bar = control.closest("header");
      if (control.closest("nav, [role=navigation], [role=banner], [role=toolbar], [role=menubar]"))
        continue;
      if (bar && !bar.closest("section, article")) continue;
      if (box(control).width > 56 || control.textContent.trim().length > 2) continue;
      const row = [above(control), above(above(control) ?? control)].find((one) =>
        one?.querySelector(HEADINGS),
      );
      const heading = row?.querySelector(HEADINGS);
      if (!heading || !above(row) || box(row).height > 96 || !isSeen(heading)) continue;
      if (
        heading.contains(control) ||
        heading.closest("a, button, label, summary") ||
        heading.querySelector("a, button")
      )
        continue;
      // Only a panel that takes room in the card is a fold-away. A popup lies over the page.
      const isOpen = control.getAttribute("aria-expanded") === "true";
      const named = document.getElementById(control.getAttribute("aria-controls") ?? "");
      const panel = named ?? (isOpen ? row.nextElementSibling : null);
      const isInCard = panel
        ? holds(above(row), panel) && !isPlaced(panel, above(row))
        : control.hasAttribute("aria-controls");
      if (isInCard && hearsClick(heading, above(row)) === false) add(control, "foldHeader", 1);
    }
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
  const over = (top, base) =>
    [0, 1, 2].map((at) => top[at] * top[3] + base[at] * (1 - top[3])).concat(1);
  const light = (colour) =>
    [0.2126, 0.7152, 0.0722].reduce((sum, share, at) => {
      const one = colour[at] / 255;
      return sum + share * (one <= 0.04045 ? one / 12.92 : ((one + 0.055) / 1.055) ** 2.4);
    }, 0);
  /** The colours that one box lays under a text, bottom first, or null when they are not known. */
  let ground;
  /** The colour of an empty page, which is dark in a dark colour scheme. */
  const canvas = () => {
    if (!ground) {
      const probe = document.createElement("i");
      probe.style.color = "Canvas";
      document.documentElement.append(probe);
      ground = rgba(getComputedStyle(probe).color);
      probe.remove();
    }
    return ground;
  };
  const layersOf = (own) => {
    const plain = [rgba(own.backgroundColor)];
    const image = own.backgroundImage;
    const all = plain[0][3] > 0 ? [plain] : [];
    if (image === "none") return all;
    const isWhole = own.backgroundSize
      .split(", ")
      .every((size) => ["auto", "auto auto", "cover", "100% 100%"].includes(size));
    if (image.includes("url(") || !image.includes("gradient(") || !isWhole) return null;
    // Each gradient lays one of its stops under a text, and the worst of them counts.
    for (const layer of image
      .split(/,(?= *(?:repeating-)?(?:linear|radial|conic)-gradient)/)
      .reverse()) {
      const stops = layer.match(
        /(?:rgba?|hsla?|hwb|oklch|oklab|lab|lch|color)\([^()]*\)|#[0-9a-f]{3,8}/gi,
      );
      if (!stops) return null;
      all.push(stops.map(rgba));
    }
    return all;
  };
  /** The layers of a pseudo element behind the whole text: none when it paints nothing there, null when not known. */
  const pseudoLayers = (element, pseudo, texts) => {
    const own = getComputedStyle(element, pseudo);
    if (
      ["none", "normal"].includes(own.content) ||
      own.display === "none" ||
      own.visibility !== "visible"
    )
      return [];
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
    const right =
      left +
      size("width") +
      (own.boxSizing === "border-box" ? 0 : size("paddingLeft") + size("paddingRight"));
    const bottom =
      top +
      size("height") +
      (own.boxSizing === "border-box" ? 0 : size("paddingTop") + size("paddingBottom"));
    if (
      texts.every(
        (text) =>
          text.right <= left || text.left >= right || text.bottom <= top || text.top >= bottom,
      )
    )
      return [];
    const isUnder =
      Number(own.zIndex) < 0 &&
      texts.every(
        (text) =>
          text.left >= left - 1 &&
          text.right <= right + 1 &&
          text.top >= top - 1 &&
          text.bottom <= bottom + 1,
      );
    return isUnder && own.opacity === "1" ? layers : null;
  };
  const isDrawing = (element) =>
    element.matches(MEDIA) ||
    layersOf(getComputedStyle(element))?.length !== 0 ||
    ownText(element) !== "";
  /** The colours that can stand behind the text at one point, or null. */
  const behindAt = (element, x, y, texts) => {
    const stack = element.getRootNode().elementsFromPoint(x, y);
    const at = stack.indexOf(element);
    if (
      at < 0 ||
      stack
        .slice(0, at)
        .some((one) => !holds(element, one) && !holds(one, element) && isDrawing(one))
    )
      return null;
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
    let colours = [canvas()];
    for (const stops of layers.reverse()) {
      colours = colours.flatMap((base) => stops.map((stop) => over(stop, base)));
      if (colours.length > 64) return null;
    }
    return colours;
  };
  /** 0 when the text can be read, the ratio times 100 when it cannot, -1 when code cannot tell. */
  const contrast = (element) => {
    const texts = textRects(element);
    const own = getComputedStyle(element);
    const words = ownText(element);
    if (texts.length === 0 || !/[\p{L}\p{N}]{2}/u.test(words) || own.textShadow !== "none")
      return -1;
    if (own.webkitTextFillColor !== own.color) return -1;
    for (let at = element; at; at = above(at)) {
      const style = getComputedStyle(at);
      if (
        style.opacity !== "1" ||
        style.filter !== "none" ||
        style.backdropFilter !== "none" ||
        style.mixBlendMode !== "normal"
      )
        return -1;
      // A background that is cut to the text draws it, such as a gradient heading.
      if (style.backgroundClip.includes("text")) return -1;
    }
    const scrolled = [];
    for (let at = above(element); at; at = above(at))
      scrolled.push([at, at.scrollLeft, at.scrollTop]);
    const was = { left: scrollX, top: scrollY, behavior: "instant" };
    element.scrollIntoView({ block: "center", inline: "nearest", behavior: "instant" });
    const colour = rgba(own.color);
    const rects = textRects(element);
    const size = parseFloat(own.fontSize);
    const least = size >= 24 || (size >= 18.66 && Number(own.fontWeight) >= 700) ? 3 : 4.5;
    let worst = 21;
    let isKnown = true;
    for (const rect of rects) {
      // One unknown point decides, and a long text has thousands of lines.
      if (!isKnown) break;
      for (const share of [0.02, 0.25, 0.5, 0.75, 0.98]) {
        const colours = behindAt(
          element,
          rect.left + rect.width * share,
          (rect.top + rect.bottom) / 2,
          rects,
        );
        if (!colours) isKnown = false;
        else {
          const text = colours.map((base) => light(over(colour, base)));
          const ground = colours.map(light);
          // A text as light as some place between two stops has no worst stop.
          if (colours.length > 1 && text[0] > Math.min(...ground) && text[0] < Math.max(...ground))
            isKnown = false;
          const ratios = ground.map(
            (one, at) => (Math.max(one, text[at]) + 0.05) / (Math.min(one, text[at]) + 0.05),
          );
          // Where the text stands on the gradient is not read, so stops that do not agree decide nothing.
          if (ratios.some((ratio) => ratio < least) && ratios.some((ratio) => ratio >= least))
            isKnown = false;
          worst = Math.min(worst, ...ratios);
        }
      }
    }
    for (const [at, left, top] of scrolled) Object.assign(at, { scrollLeft: left, scrollTop: top });
    scrollTo(was);
    if (!isKnown) return -1;
    return worst >= least ? 0 : Math.floor(worst * 100);
  };
  /** What lets clicks through is still drawn, and the point must find it. The style goes in once for all texts, because each change of it computes all styles again. */
  const withClicks = (work) => {
    const open = document.createElement("style");
    open.textContent = "*, ::before, ::after { pointer-events: auto !important }";
    document.head.append(open);
    const done = work();
    open.remove();
    return done;
  };

  /** A window that a person closed is left out of clicks or moved off the screen. */
  const isOpenWindow = (element) => {
    const rect = box(element);
    return (
      !element.closest("[inert]") &&
      rect.right > 1 &&
      rect.bottom > 1 &&
      rect.left < innerWidth - 1 &&
      rect.top < innerHeight - 1
    );
  };
  /** True when the outer box draws nothing of its own, so the two are one window. */
  const wraps = (outer, inner) =>
    outer !== inner &&
    holds(outer, inner) &&
    ink.every((item) => !holds(outer, item.element) || holds(inner, item.element));
  /** The windows that hold back the page behind them, without the outer or inner box of the same one. */
  const openWindows = () => {
    const MODAL =
      "dialog:modal, [role=dialog][aria-modal=true], [role=alertdialog][aria-modal=true]";
    const all = shown.filter((element) => element.matches(MODAL) && isOpenWindow(element));
    const own = all.filter((one) => !all.some((inner) => wraps(one, inner)));
    const isSame = (one, two) =>
      SIDES.every((side) => Math.abs(box(one)[side] - box(two)[side]) <= 1);
    return own.filter(
      (one) => !own.some((outer) => outer !== one && holds(outer, one) && isSame(outer, one)),
    );
  };
  // A button that is filled to show its state, such as a chosen row, is no main button.
  const CHOICES =
    "[aria-pressed], [aria-selected], [aria-current], [aria-checked], [role=option], [role=tab], [role=menuitemradio]";
  const windows = () => {
    const open = openWindows();
    // A short question over a window, such as "Discard the changes?", is an alert and stands there rightly.
    const plain = open.filter((element) => element.getAttribute("role") !== "alertdialog");
    if (plain.length > 1) add(plain.at(-1), "twoWindows", plain.length);
    if (pageWidth > 480) return;
    const words = (button) => (button.value || button.textContent).trim();
    // A button with no type in a form sends it, when none says that it does.
    const submits = (buttons) => {
      const named = buttons.filter((button) => button.matches("[type=submit]"));
      return named.length > 0
        ? named
        : buttons.filter((button) => button.type === "submit" && button.form);
    };
    for (const element of open) {
      const buttons = shown.filter(
        (one) => one.matches("button, input[type=submit], [role=button]") && holds(element, one),
      );
      const filled = buttons.filter(
        (one) => fills(one) && words(one) !== "" && !one.matches(CHOICES),
      );
      const [main, ...others] = filled.length === 1 ? filled : submits(buttons);
      if (!main || others.length > 0) continue;
      const endOf = (button) =>
        Math.min(innerHeight, ...clippers(button).map((holder) => innerBox(holder).bottom));
      const end = endOf(main);
      const hidden = box(main).top - end;
      // Actions that stay in view below the box that scrolls make this button a part of the content.
      const hasActions = buttons.some(
        (one) => words(one) !== "" && box(one).top >= end - 1 && box(one).bottom <= endOf(one) + 1,
      );
      if (hidden >= 0 && !hasActions) add(main, "lowAction", hidden);
    }
  };

  if (document.body) {
    const tools = {
      shown,
      ink,
      add,
      above,
      style,
      box,
      holds,
      isSeen,
      hasArea,
      isBoxed,
      fills,
      drawsSide,
      textRects,
      clippers,
      innerBox,
      isParked,
      isPlaced,
      opensMore,
      referred,
      pageWidth,
      CHOICES,
      CONTROLS,
      MEDIA,
      POPUPS,
    };
    const boxRules = MORE_RULES(tools);
    for (const rule of [
      scrollBoxes,
      flush,
      barOffset,
      bars,
      longLines,
      narrowColumn,
      deadScroll,
      wayBack,
      signIn,
      hiddenSizes,
      smallFields,
      unload,
      scriptWeight,
      layoutMotion,
      adriftHeadings,
      covered,
      stuckHidden,
      openMenus,
      barCut,
      edgeText,
      noImages,
      cutControls,
      windows,
      foldHeaders,
      ...boxRules,
    ]) {
      rule();
    }
  }
  return { found: [...found.values()], contrast, withClicks, openWindows };
};
