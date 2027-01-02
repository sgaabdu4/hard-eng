(tools) => {
  const {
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
  } = tools;
  const isShownBox = new Set(shown);
  const AXES = {
    y: {
      overflow: "overflowY",
      content: "scrollHeight",
      view: "clientHeight",
      start: "top",
      end: "bottom",
      size: "height",
    },
    x: {
      overflow: "overflowX",
      content: "scrollWidth",
      view: "clientWidth",
      start: "left",
      end: "right",
      size: "width",
    },
  };
  const canScroll = (element, axis) => ["auto", "scroll"].includes(style(element)[axis.overflow]);
  const hasRange = (element, axis) =>
    canScroll(element, axis) && element[axis.content] > element[axis.view] + 1;
  /** A page behind an open layer stands still on purpose. */
  const isBehindLayer = shown.some(
    (element) =>
      element.matches(POPUPS) ||
      (style(element).position === "fixed" &&
        box(element).height >= innerHeight * 0.8 &&
        box(element).width >= pageWidth * 0.8),
  );
  const roots = [document.documentElement, document.body];
  const isPageHeld = () =>
    roots.some((element) => ["hidden", "clip"].includes(style(element).overflowY));

  /** A box that scrolls the same way as a box around it catches the finger or the wheel before the outer one ends. */
  const nestedScroll = () => {
    for (const element of shown) {
      if (element.matches("textarea, [contenteditable]") || element.closest(`pre, ${POPUPS}`))
        continue;
      for (const axis of Object.values(AXES)) {
        if (!hasRange(element, axis)) continue;
        const outer = clippers(element).find((holder) => hasRange(holder, axis));
        // A layer over the pane, such as an open list of choices, is not part of what the pane scrolls.
        if (outer && !isPlaced(element, outer))
          add(element, "nestedScroll", box(element)[axis.size]);
      }
    }
  };

  /** How much of the end of the content is only empty room. */
  const emptyEnd = (element) => {
    const inner = innerBox(element);
    const ends = ink
      .filter((item) => item.element !== element && holds(element, item.element))
      .map((item) => item.rect.bottom);
    return ends.length
      ? Math.max(0, inner.top - element.scrollTop + element.scrollHeight - Math.max(...ends))
      : null;
  };
  /** How much of the lower part of a box nothing can bring into view. */
  const outOfReach = (element) => {
    let bottom = box(element).bottom;
    let cut = 0;
    for (const holder of clippers(element)) {
      if (hasRange(holder, AXES.y)) return cut;
      if (style(holder).overflowY === "visible") continue;
      const edge = innerBox(holder).bottom;
      cut += Math.max(0, bottom - edge);
      bottom = Math.min(bottom, edge);
    }
    let isFixed = false;
    for (let at = element; at; at = above(at)) isFixed ||= style(at).position === "fixed";
    if (isFixed || (isPageHeld() && !isBehindLayer)) cut += Math.max(0, bottom - innerHeight);
    return cut;
  };
  const lostEnd = () => {
    for (const element of shown) {
      if (!hasRange(element, AXES.y)) continue;
      const cut = outOfReach(element);
      // A panel that is cut whole is parked there.
      if (cut >= box(element).height) continue;
      const empty = emptyEnd(element);
      if (empty !== null && cut - empty >= 8) add(element, "lostEnd", cut - empty);
    }
  };
  /** A box that cuts whole lines of its text, with nothing that scrolls or opens it. */
  const lostText = () => {
    const done = new Map();
    const note = (holder, amount) => done.set(holder, Math.max(amount, done.get(holder) ?? 0));
    for (const { element, rect, kind } of ink) {
      if (kind !== "text" || element.closest(`[aria-hidden=true], ${POPUPS}`)) continue;
      const holder = clippers(element).find((one) => style(one).overflowY !== "visible");
      if (!holder) {
        const isOut =
          rect.top >= innerHeight && isPageHeld() && !isBehindLayer && !isPlaced(element, null);
        if (isOut) note(null, rect.bottom - innerHeight);
        continue;
      }
      if (
        canScroll(holder, AXES.y) ||
        holder.clientHeight <= 40 ||
        rect.top < innerBox(holder).bottom
      )
        continue;
      const isMeant =
        style(holder).webkitLineClamp !== "none" ||
        isParked(element, holder) ||
        referred.has(holder.id) ||
        opensMore(holder, element) ||
        // A row that wraps and shows its first line only leaves the rest out on purpose.
        (style(holder).flexWrap === "wrap" && style(holder).display.endsWith("flex"));
      if (!isMeant) note(holder, rect.bottom - innerBox(holder).bottom);
    }
    for (const [holder, amount] of done) add(holder, "lostText", amount);
  };

  const ROWS = "li, [role=listitem], [role=option], [role=treeitem]";
  const ACTIONS = "button, a[href], [role=button]";
  /** The one control of each row. A row with two of them, such as a field and its button, is no row that opens. */
  const actionRows = () => {
    const all = new Map();
    for (const control of shown) {
      const row = control.matches(CONTROLS) ? control.closest(ROWS) : null;
      if (row && holds(row, control)) all.set(row, all.has(row) ? null : control);
    }
    return [...all].filter(([row, action]) => action?.matches(ACTIONS) && isSeen(row));
  };
  /** A named part beside the list, which shows what the chosen row holds. */
  const hasPaneBeside = (list) => {
    const side = box(list);
    let host = above(list);
    for (let step = 0; host && step < 4; step += 1, host = above(host)) {
      const pane = [
        ...host.querySelectorAll("section, article, main, [role=region], [role=tabpanel]"),
      ].find(
        (one) =>
          one.matches("[aria-label], [aria-labelledby]") &&
          !holds(one, list) &&
          !holds(list, one) &&
          isSeen(one) &&
          box(one).top < side.bottom &&
          box(one).bottom > side.top,
      );
      if (pane) return true;
    }
    return false;
  };
  const opensOther = (action, row) => {
    if (action.matches(":disabled, [aria-disabled=true]")) return false;
    const named = (action.getAttribute("aria-controls") ?? "")
      .split(/\s+/)
      .map((id) => document.getElementById(id));
    if (named.some((one) => one && !holds(row, one))) return true;
    if (action.matches("[aria-haspopup]:not([aria-haspopup=false])")) return true;
    // A link to a part of this page opens nothing. A route behind a hash does.
    if (action.matches("a") && !/^(#(?![/!])|javascript:)/.test(action.getAttribute("href")))
      return true;
    const CHOICE = "[aria-pressed], [aria-selected], [aria-current]";
    return (action.matches(CHOICE) || row.matches(CHOICE)) && hasPaneBeside(above(row));
  };
  const showsSign = (action, row) => {
    const middle = box(row).left + box(row).width / 2;
    const isTurned = style(row).direction === "rtl";
    const isAtEnd = (rect) =>
      isTurned ? rect.left + rect.width / 2 < middle : rect.left + rect.width / 2 > middle;
    const all = [row, ...row.querySelectorAll("*")].filter(isSeen);
    // The headlines of a news page are known to open.
    if (all.some((one) => one.matches("h1, h2, h3, h4, h5, h6, [role=heading]"))) return true;
    if (all.some((one) => one.matches("[aria-hidden=true], [role=img]") && isAtEnd(box(one))))
      return true;
    if (
      all.some(
        (one) =>
          one !== action &&
          one.textContent.trim() !== "" &&
          fills(one) &&
          parseFloat(style(one).borderTopLeftRadius) > 0,
      )
    )
      return true;
    const isLinkColoured =
      action.matches("a") &&
      all.some((one) => style(one).color !== style(row).color && holds(action, one));
    if (isLinkColoured || /[›»→❯▸▶⟩>]\s*$/.test(row.innerText)) return true;
    if (
      ink.some(
        ({ element, rect, kind }) => kind === "media" && holds(row, element) && isAtEnd(rect),
      )
    )
      return true;
    if (
      all.some((one) => holds(action, one) && style(one).textDecorationLine.includes("underline"))
    )
      return true;
    return all.some((one) =>
      ["::before", "::after"].some((pseudo) => {
        const own = getComputedStyle(one, pseudo);
        if (["none", "normal"].includes(own.content)) return false;
        return (
          own.content !== '""' ||
          own.backgroundImage !== "none" ||
          own.maskImage !== "none" ||
          own.transform !== "none"
        );
      }),
    );
  };
  /** A row that opens something, and looks like plain text. */
  const noCue = () => {
    const LISTS =
      "nav, header, footer, [role=navigation], [role=menu], [role=menubar], [role=tablist], [role=toolbar]";
    /** A side bar that stays in place and marks the open page is a navigation, also when it does not say so. */
    const isSideBar = (list) => {
      for (let at = list; at; at = above(at)) {
        if (["sticky", "fixed"].includes(style(at).position))
          return at.querySelector("a[aria-current], a[data-active=true]") !== null;
      }
      return false;
    };
    const lists = new Map();
    for (const [row, action] of actionRows()) {
      if (box(row).right <= 0 || row.closest(LISTS) || !opensOther(action, row)) continue;
      lists.set(above(row), [...(lists.get(above(row)) ?? []), [row, action]]);
    }
    for (const rows of lists.values()) {
      const isStacked = rows.every(
        ([row], at) => at === 0 || box(row).top >= box(rows[at - 1][0]).bottom - 1,
      );
      if (rows.length < 2 || !isStacked || isSideBar(above(rows[0][0]))) continue;
      const bare = rows.filter(([row, action]) => !showsSign(action, row));
      if (bare.length > 0) add(bare[0][0], "noCue", bare.length);
    }
  };

  const ofPreview = (element) =>
    style(element).pointerEvents === "none" ||
    element.closest("[aria-hidden=true], [role=img], [inert]") !== null;
  /** The lowest or the highest thing that is drawn in a block, and whether it is more than text. */
  const drawnEnd = (outer, side) => {
    const isBottom = side === "bottom";
    let end = null;
    for (const element of [outer, ...outer.querySelectorAll("*")]) {
      if (!isShownBox.has(element) || ofPreview(element) || element.closest("svg *")) continue;
      const control = element === outer ? null : above(element).closest(CONTROLS);
      if (control && holds(outer, control)) continue;
      const draws =
        fills(element) || drawsSide(element, side) || style(element).boxShadow !== "none";
      const isPlainLabel =
        element.matches("button, a[href], [role=button], [role=link]") &&
        !draws &&
        element.children.length === 0;
      const lines = isPlainLabel ? textRects(element) : [];
      const isFirm =
        lines.length > 0 || draws || element.matches(`${CONTROLS}, img, svg, video, canvas, hr`);
      if (!isFirm && textRects(element).length === 0) continue;
      const rects = lines.length > 0 ? lines : [box(element)];
      const at = isBottom
        ? Math.max(...rects.map((rect) => rect.bottom))
        : Math.min(...rects.map((rect) => rect.top));
      const further = end ? (isBottom ? at - end.at : end.at - at) : 1;
      if (further > 0.5 || (further >= -0.5 && isFirm && !end.isFirm))
        end = { at, isFirm, isDrawn: draws || element.matches(MEDIA), element };
    }
    return end;
  };
  /** Two drawn blocks with no room between them. */
  const touching = () => {
    const GROUPS = `${CONTROLS}, table, [role=grid], [role=group], [role=radiogroup], [role=toolbar], [role=tablist], [role=menu], [role=menubar], [role=listbox]`;
    const isInFlow = (element) =>
      !["absolute", "fixed"].includes(style(element).position) &&
      !style(element).display.startsWith("inline");
    const isSquare = (element) =>
      ["TopLeft", "TopRight", "BottomLeft", "BottomRight"].every(
        (corner) => parseFloat(style(element)[`border${corner}Radius`]) === 0,
      );
    /** Square boxes are often stacked on purpose, as bands, rows and panes. */
    const isRound = ({ element }, corners) =>
      corners.every((corner) => parseFloat(style(element)[`border${corner}Radius`]) >= 2);
    // A thin line, such as the one between two steps, is no block.
    const isBlock = (end) =>
      end?.isDrawn && Math.min(box(end.element).height, box(end.element).width) >= 24;
    const isBand = (end) => box(end.element).width >= pageWidth - 1;
    const share = (one, two) => Math.min(one.right, two.right) - Math.max(one.left, two.left);
    for (const element of shown) {
      let before = element.previousElementSibling;
      while (before && !isShownBox.has(before)) before = before.previousElementSibling;
      if (
        !before ||
        !isInFlow(before) ||
        !isInFlow(element) ||
        ofPreview(element) ||
        above(element).closest(GROUPS)
      )
        continue;
      const [one, two] = [box(before), box(element)];
      if (two.top < one.bottom - 0.5 || two.top >= one.bottom + 1 || share(one, two) <= 1) continue;
      if (before.matches("label, legend") || element.matches("label, legend")) continue;
      // Rows of one table or list share their lines.
      const isAlike =
        before.localName === element.localName && before.className === element.className;
      if (isAlike && isSquare(before) && isSquare(element)) continue;
      const upper = drawnEnd(before, "bottom");
      const lower = drawnEnd(element, "top");
      if (!isBlock(upper) || !isBlock(lower) || (isBand(upper) && isBand(lower))) continue;
      if (
        !isRound(upper, ["BottomLeft", "BottomRight"]) &&
        !isRound(lower, ["TopLeft", "TopRight"])
      )
        continue;
      const gap = lower.at - upper.at;
      if (gap >= -0.5 && gap < 1 && share(box(upper.element), box(lower.element)) > 1)
        add(element, "touching", 1);
    }
  };

  const LEAST_TEXT = 11;
  const smallText = () => {
    for (const { element, kind } of ink) {
      const size = parseFloat(style(element).fontSize);
      // The initials in a picture of a person stand beside the name, so they are hidden from a screen reader.
      const isInitials =
        element.closest("[aria-hidden=true]") && /^\p{L}{1,2}$/u.test(element.textContent.trim());
      if (
        kind === "text" &&
        size < LEAST_TEXT &&
        !isInitials &&
        /[\p{L}\p{N}]/u.test(element.textContent)
      )
        add(element, "smallText", LEAST_TEXT - size);
    }
  };

  /** A drawn button whose few words do not stand on one line. */
  const wrappedLabel = () => {
    for (const button of shown) {
      if (
        !button.matches("button, [role=button], a[href]") ||
        !isBoxed(button) ||
        style(button).display === "inline"
      )
        continue;
      // A choice in a list reads like a line of text: its words start at the left, where a drawn button centres them.
      if (button.matches("button") && ["left", "start"].includes(style(button).textAlign)) continue;
      const outer = box(button);
      const isInside = ({ rect }) =>
        rect.top > outer.top - 1 &&
        rect.bottom < outer.bottom + 1 &&
        rect.left > outer.left - 1 &&
        rect.right < outer.right + 1;
      const texts = ink.filter(
        (item) => item.kind === "text" && holds(button, item.element) && isInside(item),
      );
      // Parts that are laid out below each other, such as a name and a price, are no broken label.
      const parts = [...new Set(texts.map((item) => item.element))].filter(
        (one) => one !== button && !style(one).display.startsWith("inline"),
      );
      const isApart = (one, two) =>
        box(one).bottom <= box(two).top + 1 || box(two).bottom <= box(one).top + 1;
      const isStacked = parts.some((one, at) =>
        parts.slice(at + 1).some((two) => isApart(one, two)),
      );
      if (isStacked || button.innerText.trim().length > 40) continue;
      const rects = texts.map((item) => item.rect).sort((one, two) => one.top - two.top);
      const lines = rects.filter(
        (rect, at) => at === 0 || rect.top >= rects[at - 1].bottom - rect.height / 2,
      );
      if (lines.length > 1) add(button, "wrappedLabel", lines.length);
    }
  };

  /** False for a height in per cent of a box that has none of its own, which counts as no height. */
  const hasOwnHeight = (picture) => {
    const height = String(picture.computedStyleMap().get("height"));
    if (!height.endsWith("%")) return height !== "auto";
    const probe = document.createElement("div");
    probe.style.cssText = `height: ${height}; width: 0; padding: 0; border: 0; min-height: 0`;
    picture.after(probe);
    const isDefinite = probe.getBoundingClientRect().height > 0;
    probe.remove();
    return isDefinite;
  };
  const CELLS = 24;
  const MOST_SHIFT = 0.1;
  /** Lays the first screen out as it stands before the pictures have come, and compares it with the page as it is. */
  const lateMedia = () => {
    const late = [];
    for (const picture of shown) {
      if (
        !picture.naturalHeight ||
        /^data:/.test(picture.currentSrc) ||
        box(picture).top >= innerHeight
      )
        continue;
      const ratio = style(picture).aspectRatio;
      if (ratio !== "auto" && !/\b0 \/ 0\b/.test(ratio)) continue;
      const isTall = !hasOwnHeight(picture);
      const isWide = String(picture.computedStyleMap().get("width")) === "auto";
      if (isTall || isWide)
        late.push({ picture, isTall, isWide, was: picture.getAttribute("style") });
    }
    if (late.length === 0) return;
    const pictures = new Set(late.map(({ picture }) => picture));
    const rest = shown.filter((element) => !pictures.has(element));
    for (const { picture, isTall, isWide } of late) {
      if (isTall) picture.style.setProperty("height", "0", "important");
      if (isWide) picture.style.setProperty("width", "0", "important");
    }
    const before = rest.map((element) => element.getBoundingClientRect());
    for (const { picture, was } of late) {
      if (was === null) picture.removeAttribute("style");
      else picture.setAttribute("style", was);
    }
    // The share of the screen that moves, times how far it moves: the layout shift of the browser.
    const cells = new Set();
    let far = 0;
    rest.forEach((element, at) => {
      const [one, two] = [before[at], box(element)];
      const distance = Math.max(Math.abs(one.left - two.left), Math.abs(one.top - two.top));
      if (distance < 3 || !hasArea(one)) return;
      const seen = [one, two].filter(
        (rect) =>
          rect.top < innerHeight && rect.bottom > 0 && rect.left < innerWidth && rect.right > 0,
      );
      if (seen.length > 0)
        far = Math.max(far, Math.min(distance, Math.max(innerWidth, innerHeight)));
      for (const rect of seen) {
        const cell = (value, size) =>
          Math.min(CELLS, Math.max(0, Math.round((value / size) * CELLS)));
        for (let y = cell(rect.top, innerHeight); y < cell(rect.bottom, innerHeight); y += 1) {
          for (let x = cell(rect.left, innerWidth); x < cell(rect.right, innerWidth); x += 1)
            cells.add(y * CELLS + x);
        }
      }
    });
    const shift = (cells.size / CELLS ** 2) * (far / Math.max(innerWidth, innerHeight));
    if (shift <= MOST_SHIFT) return;
    const worst = late.reduce((most, one) =>
      box(one.picture).height > box(most.picture).height ? one : most,
    );
    add(worst.picture, "lateMedia", far);
  };

  const NEAR = 4;
  /** A tinted block on the line of a card, where what stands above or below it keeps its distance. */
  const flushBlock = () => {
    for (const element of shown) {
      const card = above(element);
      const rect = box(element);
      const inner = innerBox(card);
      // A label, such as a tag in the corner of a price card, stands on the line on purpose.
      if (rect.width < (inner.right - inner.left) / 2) continue;
      if (!ink.some((item) => item.kind === "text" && holds(element, item.element))) continue;
      const sides = ["left", "right"].filter((side) => drawsSide(card, side));
      const gap = (one, side) =>
        side === "left" ? one.left - inner.left : inner.right - one.right;
      const isDrawnAt = (side) => fills(element) || drawsSide(element, side);
      const flush = sides.filter(
        (side) => isDrawnAt(side) && gap(rect, side) > -0.5 && gap(rect, side) < NEAR,
      );
      // From edge to edge is a band, a header or a chosen row.
      const reached = ["left", "right"].filter((side) => gap(rect, side) < NEAR);
      if (flush.length !== 1 || reached.length !== 1) continue;
      const [side] = flush;
      const others = [...card.children].filter(
        (other) => other !== element && isSeen(other) && !isPlaced(other, card),
      );
      const isStacked = (other) =>
        box(other).bottom <= rect.top + 1 || box(other).top >= rect.bottom - 1;
      const keeps = (other) => {
        const inside = ink
          .filter((item) => holds(other, item.element))
          .map((item) => gap(item.rect, side));
        return inside.length > 0 && Math.min(...inside) >= 8;
      };
      if (others.length > 0 && others.every(isStacked) && others.every(keeps))
        add(element, "flushBlock", NEAR - Math.max(0, gap(rect, side)));
    }
  };

  const FAR = 1000;
  /** Rows of a list whose ends stand so far apart that the eye loses the line between them. */
  const farEnds = () => {
    if (innerWidth <= FAR) return;
    // The bars above and below a table are no rows of one list: they are not alike, or the table parts them.
    const form = (row) =>
      row.matches("tr, li, [role=row], [role=listitem]")
        ? row.localName
        : [row.localName, row.className, ...[...row.children].map((one) => one.localName)].join(
            " ",
          );
    const lists = [];
    const open = new Map();
    for (const row of shown) {
      const rect = box(row);
      if (rect.width <= FAR) continue;
      const holder = above(row);
      if (rect.height >= 160) {
        open.delete(holder);
        continue;
      }
      const forms = open.get(holder) ?? new Map();
      open.set(holder, forms);
      if (!forms.has(form(row))) {
        const list = { holder, rows: new Map() };
        forms.set(form(row), list);
        lists.push(list);
      }
      forms.get(form(row)).rows.set(row, []);
    }
    const long = lists.filter((list) => list.holder && list.rows.size >= 3);
    const rows = new Map(long.flatMap((list) => [...list.rows]));
    if (rows.size === 0) return;
    const put = (element, rect) => {
      for (let at = element; at; at = above(at))
        if (at !== element && rows.has(at)) rows.get(at).push(rect);
    };
    for (const item of ink) put(item.element, item.rect);
    // A bar or a line of dots leads the eye. A drawn box around content does not.
    for (const element of shown)
      if (!element.firstChild && (fills(element) || drawsSide(element, "bottom")))
        put(element, box(element));
    const widest = (rects) => {
      let end = Infinity;
      let most = 0;
      for (const rect of rects.sort((one, other) => one.left - other.left)) {
        most = Math.max(most, rect.left - end);
        end = end === Infinity ? rect.right : Math.max(end, rect.right);
      }
      return most;
    };
    for (const { holder, rows: list } of long) {
      const tops = new Set([...list.keys()].map((row) => Math.round(box(row).top)));
      const gaps = [...list.values()].map(widest).filter((gap) => gap >= FAR);
      if (tops.size === list.size && gaps.length >= 3 && gaps.length >= list.size * 0.6)
        add(holder, "farEnds", Math.min(...gaps));
    }
  };

  /** A box that shall stand still over the page, inside a parent that makes it move with the page. */
  const fixedLost = () => {
    const holder = (element) => {
      for (let at = above(element); at && at !== document.documentElement; at = above(at)) {
        const own = style(at);
        const isHolder =
          [
            "transform",
            "translate",
            "scale",
            "rotate",
            "perspective",
            "filter",
            "backdropFilter",
          ].some((name) => own[name] !== "none") ||
          /transform|perspective|filter|translate|scale|rotate/.test(own.willChange) ||
          /paint|layout|strict|content/.test(own.contain);
        if (isHolder) return at;
      }
      return null;
    };
    const isHeld = (element) => {
      // A sticky header stands still too, and so does the menu inside it.
      for (let at = element; at; at = above(at))
        if (["fixed", "sticky"].includes(style(at).position)) return true;
      return false;
    };
    const root = document.documentElement;
    for (const element of shown) {
      if (style(element).position !== "fixed") continue;
      const parent = holder(element);
      if (!parent || isHeld(parent)) continue;
      const rect = box(parent);
      const isWindow =
        Math.abs(rect.top) < 1 &&
        Math.abs(rect.height - innerHeight) < 1 &&
        root.scrollHeight <= innerHeight + 1;
      if (!isWindow) add(element, "fixedLost", 1);
    }
  };
  const withText = new Set();
  for (const { element, kind } of ink)
    for (let at = kind === "text" && element; at && !withText.has(at); at = above(at))
      withText.add(at);

  /** Two buttons beside each other that say the same, so nobody can tell what the second one does. */
  const sameButton = () => {
    const isButton = (element) =>
      element instanceof HTMLElement && element.matches("button, [role=button]");
    const known = new Map();
    const seenWords = (element) => {
      const walker = document.createTreeWalker(element, NodeFilter.SHOW_TEXT);
      const words = [];
      while (walker.nextNode())
        if (walker.currentNode.parentElement?.checkVisibility())
          words.push(walker.currentNode.data);
      return words.join(" ");
    };
    /** All that a button is called: its words and the names that its page gives it. */
    const said = (element) => {
      if (!known.has(element)) {
        const ids = (element.getAttribute("aria-labelledby") ?? "").split(/\s+/).filter(Boolean);
        const others = [...ids.map((id) => document.getElementById(id)), ...(element.labels ?? [])];
        const names = [
          seenWords(element),
          element.ariaLabel,
          element.title,
          ...others.map((one) => one?.textContent),
        ];
        known.set(
          element,
          names.map((name) => (name ?? "").replace(/\s+/g, " ").trim().toLowerCase()),
        );
      }
      return known.get(element);
    };
    const isOff = (button) => button.matches(`:disabled, [aria-disabled=true], ${CHOICES}`);
    /** The buttons that say the same in the row of this one, to one side; the row ends after 20 parts without one. */
    const equals = (button, called, next) => {
      const rect = box(button);
      const found = [];
      for (let at = button[next], left = 20; at && left > 0; at = at[next], left -= 1) {
        if (!isShownBox.has(at)) continue;
        const other = box(at);
        const isBeside = other.bottom > rect.top && other.top < rect.bottom;
        if (!isBeside || !isButton(at)) break;
        if (said(at).join("\n") === called) {
          found.push(at);
          left = 21;
        }
      }
      return found;
    };
    for (const button of shown) {
      if (!isButton(button) || isOff(button)) continue;
      const [words, ...names] = said(button);
      if (!/\p{L}{2}/u.test(words) || words.length > 40) continue;
      const called = [words, ...names].join("\n");
      const before = equals(button, called, "previousElementSibling");
      // A row is told once, at its first button that works.
      if (before.some((one) => !isOff(one))) continue;
      const count = 1 + before.length + equals(button, called, "nextElementSibling").length;
      if (count > 1) add(button, "sameButton", count);
    }
  };

  /** A thick line at one side of a box with round corners bends at its ends. */
  const bentStripe = () => {
    const ENDS = {
      Left: ["TopLeft", "BottomLeft"],
      Right: ["TopRight", "BottomRight"],
      Top: ["TopLeft", "TopRight"],
      Bottom: ["BottomLeft", "BottomRight"],
    };
    for (const element of shown) {
      const own = style(element);
      const rect = box(element);
      if (own.borderRadius === "0px" || !withText.has(element) || rect.width < 24) continue;
      const width = (side) =>
        own[`border${side}Style`] === "none" ? 0 : parseFloat(own[`border${side}Width`]);
      const [side, ...more] = Object.keys(ENDS).filter((one) => width(one) >= 3);
      const isAlone = side && Object.keys(ENDS).every((one) => one === side || width(one) <= 1);
      if (!isAlone || more.length > 0 || !drawsSide(element, side.toLowerCase())) continue;
      // The thick foot of a button or a key is its shape.
      if (side === "Bottom" && element.matches(`${CONTROLS}, kbd`)) continue;
      if (ENDS[side].some((corner) => parseFloat(own[`border${corner}Radius`]) >= 2))
        add(element, "bentStripe", width(side));
    }
  };

  /** A name in the navigation of a wide screen that is cut, and that nothing gives whole. */
  const cutName = () => {
    if (innerWidth < 1024) return;
    for (const element of shown) {
      if (
        style(element).textOverflow !== "ellipsis" ||
        element.scrollWidth <= element.clientWidth + 1
      )
        continue;
      const action = element.closest(
        "a, button, [role=button], [role=link], [role=tab], [role=menuitem]",
      );
      if (!action || !element.closest("nav, aside, [role=navigation]")) continue;
      if (element.clientWidth < 24) continue;
      const plain = (text) => (text ?? "").replace(/\s+/g, " ").trim();
      const words = plain(element.textContent);
      // What follows the name, as the start of a message, may be cut.
      if (!plain(action.textContent).startsWith(words)) continue;
      const holders = [
        element,
        action,
        action.closest("[title]"),
        ...action.querySelectorAll("[title]"),
      ];
      // A count after the name need not be in it.
      const whole = words.replace(/ ?\(?\d+\)?$/, "");
      const isGiven = holders.some((one) =>
        ["title", "aria-label"].some((name) => {
          const given = plain(one?.getAttribute(name));
          return given !== "" && given.includes(whole);
        }),
      );
      if (
        !isGiven &&
        !action.matches("[aria-describedby], [data-state=closed]:not([aria-expanded])")
      )
        add(element, "cutName", element.scrollWidth - element.clientWidth);
    }
  };

  return [
    nestedScroll,
    lostEnd,
    lostText,
    noCue,
    touching,
    smallText,
    wrappedLabel,
    lateMedia,
    flushBlock,
    farEnds,
    fixedLost,
    sameButton,
    bentStripe,
    cutName,
  ];
};
