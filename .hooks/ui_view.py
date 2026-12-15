"""The view facts of a capture: for each measured element, its box, whether the window and every clipping box show it whole, and what covers its centre."""

VIEW_RULES = {"covered-text": "Widths", "clipped-menu": "Widths"}
_VIEW_JS = r"""const viewPort = { left: 0, top: 0, right: innerWidth, bottom: innerHeight, by: ["", "", "", ""], of: [null, null, null, null] };
const viewRooms = new Map(), viewInsides = new Map();
const pageBox = (n) => n === document.body || n === document.documentElement;
const holdsFixed = (t) => [t.transform, t.translate, t.scale, t.rotate, t.filter, t.backdropFilter, t.perspective].some((value) => value !== "none") || /paint|layout|strict|content/.test(t.contain) || /transform|filter|perspective/.test(t.willChange);
const holderOf = (el, s) => {
  if (s.position !== "absolute" && s.position !== "fixed") return el.parentElement;
  let n = el.parentElement;
  while (n && !pageBox(n)) { const t = getComputedStyle(n); if ((s.position === "absolute" && t.position !== "static") || holdsFixed(t)) return n; n = n.parentElement; }
  return null;
};
const roomOf = (el) => {
  if (!viewRooms.has(el)) {
    const s = getComputedStyle(el), holder = holderOf(el, s);
    viewRooms.set(el, holder && !pageBox(holder) ? insideOf(holder) : viewPort);
  }
  return viewRooms.get(el);
};
const insideOf = (n) => {
  if (!viewInsides.has(n)) {
    const room = roomOf(n), s = getComputedStyle(n), cutX = s.overflowX !== "visible", cutY = s.overflowY !== "visible";
    if ((!cutX && !cutY) || s.display === "contents") viewInsides.set(n, room);
    else {
      const b = scaledBox(n), left = b.left + n.clientLeft * b.scaleX, top = b.top + n.clientTop * b.scaleY;
      const own = [left, top, left + n.clientWidth * b.scaleX, top + n.clientHeight * b.scaleY], keep = [room.left, room.top, room.right, room.bottom];
      const by = [...room.by], of = [...room.of], who = name(n);
      [0, 1, 2, 3].forEach((i) => { if (i % 2 ? cutY : cutX) { const tighter = i < 2 ? own[i] > keep[i] : own[i] < keep[i]; if (tighter) { keep[i] = own[i]; by[i] = who; of[i] = n; } } });
      viewInsides.set(n, { left: keep[0], top: keep[1], right: keep[2], bottom: keep[3], by, of });
    }
  }
  return viewInsides.get(n);
};
const pageScroller = document.scrollingElement;
const VIEW_CONTROLS = CONTROLS + ",summary,label[for],label:has(input:not([type=hidden]),select,textarea),[role=tab],[role=switch],[role=checkbox],[role=radio],[role=slider],[role=combobox],[role=textbox],[role=spinbutton],[role=menuitem],[role=menuitemcheckbox],[role=menuitemradio],[role=option],[role=treeitem],[contenteditable]:not([contenteditable=false])";
const rootOverflow = getComputedStyle(document.documentElement);
const isInnerScrollBox = (n) => n !== pageScroller && n !== document.documentElement
  && (n !== document.body || !bodyOverflowPropagates(rootOverflow));
const stickyScroller = (el) => {
  for (let n = el.parentElement; n && isInnerScrollBox(n); n = n.parentElement) {
    const s = getComputedStyle(n);
    if (s.display !== "contents" && s.overflowY !== "visible" && s.overflowY !== "clip") return n;
  }
  return pageScroller;
};
const scrollerTop = (scroller) => scroller === pageScroller ? 0 : scroller.getBoundingClientRect().top + scroller.clientTop;
const movesTextUp = (scroller) => {
  for (let n = scroller; n; n = n.parentElement) {
    const s = getComputedStyle(n), [x, y = x] = s.scale.split(" ");
    if (parseFloat(y) <= 0 || s.rotate !== "none" || (s.transform !== "none" && new DOMMatrixReadOnly(s.transform).m22 <= 0)) return false;
  }
  return true;
};
const movesWithScroller = (el, scroller, style, top, distance) => {
  for (let n = el; n !== scroller; n = n.parentElement) {
    const s = getComputedStyle(n);
    if (s.position === "fixed" && !n.offsetParent) return false;
    if ((s.position === "absolute" || s.position === "fixed") && scroller !== pageScroller && !scroller.contains(n.offsetParent ?? null)) return false;
    if (s.position === "absolute" && scroller === document.body && scroller !== pageScroller
      && n.offsetParent === scroller && style.position === "static" && !holdsFixed(style)) return false;
    if (s.position === "sticky" && stickyScroller(n) === scroller) {
      const box = n.getBoundingClientRect();
      if (s.bottom !== "auto") {
        const pin = top + scroller.clientHeight - parseFloat(s.bottom);
        if (!s.bottom.endsWith("px") || box.bottom >= pin - 1) return false;
      }
      if (s.top !== "auto") {
        const pin = top + parseFloat(s.top);
        if (!s.top.endsWith("px") || box.top < pin + distance) return false;
      }
    }
  }
  return true;
};
const scrollCanClear = (el, scroller, box, edgeFor, travel = Infinity) => {
  const style = getComputedStyle(scroller);
  const scrollable = scroller === pageScroller ? pageScrolls() : scrollsY(scroller, style);
  if (!scrollable) return false;
  const verticalWriting = style.writingMode !== "horizontal-tb";
  const reverse = (style.display === "flex" || style.display === "inline-flex")
    && style.flexDirection === (verticalWriting ? "row-reverse" : "column-reverse");
  const snap = style.scrollSnapType.split(" ", 1)[0];
  if (reverse || snap === "y" || snap === "both" || snap === (verticalWriting ? "inline" : "block")) return false;
  if (!movesTextUp(scroller) || (scroller !== pageScroller && Math.abs(scroller.getBoundingClientRect().height - scroller.offsetHeight) > 1)) return false;
  const fragments = textFragments(el, box, scroller), top = scrollerTop(scroller);
  if (!fragments) return false;
  const port = scroller === pageScroller ? { top, bottom: innerHeight } : clipBounds(
    { top, bottom: top + scroller.clientHeight }, scroller, document.body);
  let distance = 0, movingTop = Infinity;
  for (const fragment of fragments) {
    const shift = Math.max(0, fragment.bottom - Math.min(edgeFor(fragment), port.bottom));
    const owner = fragment.owner;
    const moves = owner && movesWithScroller(owner, scroller, style, top, shift);
    if (shift && !moves) return false;
    if (moves) movingTop = Math.min(movingTop, fragment.top);
    distance = Math.max(distance, shift);
  }
  const remaining = scroller.scrollHeight - scroller.clientHeight - scroller.scrollTop;
  return movingTop - distance >= Math.max(0, port.top) && Math.min(remaining, travel) >= distance;
};
const inFlowBox = (el) => {
  const s = getComputedStyle(el);
  return el.getClientRects().length && s.cssFloat === "none" && !/^(absolute|fixed)$/.test(s.position);
};
const previousFlowBox = (el, parent) => {
  for (let n = el; n !== parent;) {
    if (!n.previousElementSibling) { n = n.parentElement; continue; }
    n = n.previousElementSibling;
    while (getComputedStyle(n).display === "contents" && n.lastElementChild) n = n.lastElementChild;
    if (inFlowBox(n)) return n;
  }
  return null;
};
const flowChildren = (el) => [...el.children].flatMap((n) => getComputedStyle(n).display === "contents" ? flowChildren(n) : [n]);
const flexOrder = (parent) => flowChildren(parent).filter(inFlowBox)
  .sort((a, b) => +getComputedStyle(a).order - +getComputedStyle(b).order);
const adjoiningMargin = (previous, following) => {
  let positive = Math.max(0, following), negative = Math.min(0, following);
  for (let n = previous; n;) {
    const s = getComputedStyle(n);
    if (n !== previous && s.display.startsWith("inline")) break;
    const margin = parseFloat(s.marginBottom) || 0;
    positive = Math.max(positive, margin);
    negative = Math.min(negative, margin);
    if (s.display !== "block" || !/^(visible|clip)$/.test(s.overflowY) || parseFloat(s.paddingBottom)
      || parseFloat(s.borderBottomWidth) || parseFloat(s.minHeight) || /layout|paint|content|strict/.test(s.contain)
      || n.computedStyleMap().get("height")?.value !== "auto") break;
    n = flowChildren(n).findLast(inFlowBox);
  }
  return positive + negative;
};
const gapLength = (gap, height) => {
  if (gap instanceof CSSUnitValue) return gap.unit === "percent" ? gap.value * height / 100 : gap.unit === "number" ? gap.value : gap.to("px").value;
  if (gap instanceof CSSMathSum) return [...gap.values].reduce((sum, term) => sum + gapLength(term, height), 0);
  if (gap instanceof CSSMathNegate) return -gapLength(gap.value, height);
  if (gap instanceof CSSMathMin) return Math.min(...[...gap.values].map((term) => gapLength(term, height)));
  if (gap instanceof CSSMathMax) return Math.max(...[...gap.values].map((term) => gapLength(term, height)));
  if (gap instanceof CSSMathClamp) return Math.max(gapLength(gap.lower, height), Math.min(gapLength(gap.value, height), gapLength(gap.upper, height)));
  return 0;
};
const columnGap = (el) => {
  const gap = el.computedStyleMap().get("row-gap");
  if (gap instanceof CSSKeywordValue || gap.unit === "px") return gapLength(gap, 0);
  for (let n = el; ; n = n.parentElement) {
    const height = n.computedStyleMap().get("height");
    const relativeHeight = height?.unit === "percent" || (height instanceof CSSMathValue && /%/.test(height.toString()));
    if (height?.unit === "px" || (n === document.documentElement && relativeHeight)) {
      const style = getComputedStyle(el);
      return gapLength(gap, el.clientHeight - parseFloat(style.paddingTop) - parseFloat(style.paddingBottom));
    }
    const parent = n.parentElement && getComputedStyle(n.parentElement), style = getComputedStyle(n);
    const alignment = style.alignSelf === "auto" ? parent?.alignItems : style.alignSelf;
    const flexSized = height?.value === "auto" && parent && /^(inline-)?flex$/.test(parent.display)
      && parent.writingMode === "horizontal-tb" && (parent.flexDirection.startsWith("column")
        ? +style.flexGrow > 0 || /(?:px|%)$/.test(style.flexBasis) : parent.flexWrap === "nowrap" && /^(normal|stretch)$/.test(alignment));
    if (n === document.documentElement || (!relativeHeight && !flexSized)) return gapLength(gap, 0);
  }
};
const axisTransform = (transform) => {
  const matrix = new DOMMatrix(transform === "none" ? undefined : transform);
  const axes = { x: matrix.m41, y: matrix.m42, scaleX: matrix.m11, scaleY: matrix.m22 };
  matrix.m11 = matrix.m22 = 1;
  matrix.m41 = matrix.m42 = matrix.m43 = 0;
  return matrix.isIdentity ? axes : null;
};
const stickyTravel = memo((bar) => {
  let holder = bar.parentElement;
  while (getComputedStyle(holder).display === "contents") holder = holder.parentElement;
  const parent = getComputedStyle(holder);
  const column = (parent.display === "flex" || parent.display === "inline-flex")
    && parent.flexDirection === "column" && parent.writingMode === "horizontal-tb";
  const items = column ? flexOrder(holder) : [];
  const previous = column ? items[items.indexOf(bar) - 1] : previousFlowBox(bar, holder);
  if (!previous) return 0;
  const siblingStyle = getComputedStyle(previous);
  const shiftY = siblingStyle.translate.split(" ")[1] ?? "0px";
  const relative = siblingStyle.position === "relative" ? siblingStyle.top : "auto";
  const fromBottom = relative === "auto" && siblingStyle.position === "relative";
  const offset = fromBottom ? siblingStyle.bottom : relative;
  const matrix = axisTransform(siblingStyle.transform);
  if ((parent.display !== "block" && parent.display !== "flow-root" && !column)
    || siblingStyle.position === "sticky"
    || (offset !== "auto" && !offset.endsWith("px"))
    || !shiftY.endsWith("px")
    || siblingStyle.rotate !== "none" || siblingStyle.scale !== "none"
    || matrix?.scaleX !== 1 || matrix.scaleY !== 1) return 0;
  const barStyle = getComputedStyle(bar);
  const before = parseFloat(siblingStyle.marginBottom) || 0, after = parseFloat(barStyle.marginTop) || 0;
  const margins = column ? before + after : adjoiningMargin(previous, after);
  const gap = column ? columnGap(holder) : 0;
  const offsetY = offset === "auto" ? 0 : parseFloat(offset) * (fromBottom ? -1 : 1);
  const previousBottom = previous.getBoundingClientRect().bottom - matrix.y - parseFloat(shiftY) - offsetY;
  let flowTop = previousBottom + margins + gap;
  if (column && /^space-(between|around|evenly)$/.test(parent.justifyContent)) {
    const contentHeight = holder.clientHeight - parseFloat(parent.paddingTop) - parseFloat(parent.paddingBottom);
    const occupied = items.reduce((sum, item) => {
      const s = getComputedStyle(item);
      return sum + item.offsetHeight + parseFloat(s.marginTop) + parseFloat(s.marginBottom);
    }, gap * (items.length - 1));
    const spaces = { "space-between": items.length - 1, "space-around": items.length, "space-evenly": items.length + 1 };
    flowTop += Math.max(0, contentHeight - occupied) / spaces[parent.justifyContent];
  }
  return Math.max(0, flowTop - bar.getBoundingClientRect().top);
});
const scrollCanClearBar = (el, box, anchor, edgeFor, travel) => {
  for (let n = el; n && isInnerScrollBox(n); n = n.parentElement) {
    if (n === anchor) return scrollCanClear(el, n, box, edgeFor, travel);
    if (scrollCanClear(el, n, box, edgeFor)) return true;
  }
  return anchor === pageScroller && scrollCanClear(el, pageScroller, box, edgeFor, travel);
};
const pointIn = (r, x, y) => x >= r.left && x <= r.right && y >= r.top && y <= r.bottom;
const coveringPaint = (n, s) => n.matches("img,video,canvas,svg") || painted(n, s) || rgb(s.backgroundColor)[3] >= 0.99;
const visibleFill = (n, s) => n.matches("img,video,canvas") || s.backgroundImage !== "none" || s.backdropFilter !== "none" || opaque(s.backgroundColor);
const hasBorder = (s) => [s.borderTopWidth, s.borderRightWidth, s.borderBottomWidth, s.borderLeftWidth].some((width) => parseFloat(width) > 0);
const generatedParts = (el) => ["::before", "::after"].map((part) => getComputedStyle(el, part))
  .filter((s) => s.display !== "none" && s.visibility === "visible" && +s.opacity > 0 && s.content !== "none" && s.content !== "normal"
    && !s.scale.split(" ").some((value) => parseFloat(value) === 0));
const generatedText = (el) => generatedParts(el).filter((s) => /^(["']).+\1$/.test(s.content));
const positionedPart = (part) => part.position === "absolute" || part.position === "fixed";
const scaledBox = (el, rect = el.getBoundingClientRect()) => ({
  ...rect.toJSON(),
  scaleX: el.offsetWidth ? rect.width / el.offsetWidth : 1,
  scaleY: el.offsetHeight ? rect.height / el.offsetHeight : 1,
});
const partOffset = (start, end, marginStart, marginEnd, partSize, ownerSize) => {
  if (start.endsWith("px")) return parseFloat(start) + (parseFloat(marginStart) || 0);
  if (end.endsWith("px")) return ownerSize - partSize - parseFloat(end) - (parseFloat(marginEnd) || 0);
  return NaN;
};
const partBounds = (el, part) => {
  const matrix = axisTransform(part.transform);
  if (!positionedPart(part) || !part.height.endsWith("px") || !matrix) return null;
  const fixed = part.position === "fixed";
  let owner = el;
  for (; owner; owner = owner.parentElement) {
    const s = getComputedStyle(owner);
    if ((!fixed && s.position !== "static") || holdsFixed(s)) break;
  }
  if (!owner && !fixed) return null;
  const box = owner ? scaledBox(owner) : { top: 0, left: 0, scaleX: 1, scaleY: 1 };
  const extra = part.boxSizing === "border-box" ? 0 : [part.paddingTop, part.paddingBottom, part.borderTopWidth, part.borderBottomWidth]
    .reduce((sum, length) => sum + parseFloat(length), 0);
  const height = parseFloat(part.height) + extra;
  const [scaleX, scaleY = scaleX] = (part.scale === "none" ? "1" : part.scale).split(" ").map(Number);
  const partScaleX = scaleX * matrix.scaleX, partScaleY = scaleY * matrix.scaleY;
  if (!(partScaleX > 0 && partScaleY > 0) || part.rotate !== "none") return null;
  const [originX, originY] = part.transformOrigin.split(" ");
  const origin = (value, axis) => parseFloat(value) * (value.endsWith("%") ? axis / 100 : 1);
  const offset = part.translate.split(" ")[1] ?? "0px";
  if (!/^[-.\d]+(px|%)$/.test(offset)) return null;
  const dy = offset.endsWith("%") ? parseFloat(offset) * height / 100 : parseFloat(offset);
  const baseY = partOffset(part.top, part.bottom, part.marginTop, part.marginBottom, height, owner?.clientHeight ?? innerHeight);
  if (!Number.isFinite(baseY)) return null;
  const localY = (owner ? owner.clientTop - owner.scrollTop : 0) + baseY + dy + scaleY * matrix.y + (1 - partScaleY) * origin(originY, height);
  const top = box.top + localY * box.scaleY, visibleHeight = height * partScaleY * box.scaleY;
  const vertical = { top, bottom: top + visibleHeight, height: visibleHeight, scaleY: partScaleY * box.scaleY, owner };
  if (!part.width.endsWith("px")) return vertical;
  const width = parseFloat(part.width) + (part.boxSizing === "border-box" ? 0 : [part.paddingLeft, part.paddingRight, part.borderLeftWidth, part.borderRightWidth]
    .reduce((sum, length) => sum + parseFloat(length), 0));
  const offsetX = part.translate === "none" ? "0px" : part.translate.split(" ")[0];
  if (!/^[-.\d]+(px|%)$/.test(offsetX)) return vertical;
  const dx = offsetX.endsWith("%") ? parseFloat(offsetX) * width / 100 : parseFloat(offsetX);
  const baseX = partOffset(part.left, part.right, part.marginLeft, part.marginRight, width, owner?.clientWidth ?? pageScroller.clientWidth);
  if (!Number.isFinite(baseX)) return vertical;
  const localX = (owner ? owner.clientLeft - owner.scrollLeft : 0) + baseX + scaleX * matrix.x + dx + (1 - partScaleX) * origin(originX, width);
  const left = box.left + localX * box.scaleX, visibleWidth = width * partScaleX * box.scaleX;
  return { ...vertical, left, right: left + visibleWidth, width: visibleWidth, scaleX: partScaleX * box.scaleX };
};
const generatedBottom = (el, box, generated) => {
  const s = getComputedStyle(el);
  const inline = generated.every((part) => part.display === "inline" && part.position === "static"
    && part.verticalAlign === "baseline" && part.fontSize === s.fontSize && part.lineHeight === s.lineHeight);
  const padding = inline && s.display === "block" && s.writingMode === "horizontal-tb" && s.transform === "none"
    ? parseFloat(s.paddingBottom) + parseFloat(s.borderBottomWidth) : 0;
  return box.bottom - padding;
};
const clipBounds = (box, parent, el, overflow = parent, moving = null) => {
  let { left = -Infinity, right = Infinity, top, bottom } = box;
  let contentTop, contentBottom;
  for (let n = parent; el.contains(n); n = n.parentElement) {
    if (n === moving) { contentTop = top; contentBottom = bottom; }
    const style = getComputedStyle(n);
    if (style.clipPath !== "none") {
      const inset = insetPaint(scaledBox(n), style.clipPath);
      left = Math.max(left, inset.left); right = Math.min(right, inset.right);
      top = Math.max(top, inset.top); bottom = Math.min(bottom, inset.bottom);
    }
    const paint = /paint|strict|content/.test(style.contain);
    if (n === overflow) overflow = /^(absolute|fixed)$/.test(style.position) ? n.offsetParent : n.parentElement;
    else if (!paint) continue;
    if (!paint && n === document.body && bodyOverflowPropagates(rootOverflow)) continue;
    const cutX = paint || style.overflowX !== "visible", cutY = paint || style.overflowY !== "visible";
    if (style.display === "contents" || style.display === "inline" || (!cutX && !cutY)) continue;
    const rect = scaledBox(n), clipTop = rect.top + n.clientTop * rect.scaleY, clipLeft = rect.left + n.clientLeft * rect.scaleX;
    const width = n.clientWidth * rect.scaleX, height = n.clientHeight * rect.scaleY;
    const margin = parseFloat(style.overflowClipMargin) || 0;
    if (n === moving && (bottom <= clipTop || top >= clipTop + height)) return { left, right, top, bottom: top };
    if (n !== moving && cutY) {
      const extra = paint || style.overflowY === "clip" ? margin * rect.scaleY : 0;
      top = Math.max(top, clipTop - extra);
      bottom = Math.min(bottom, clipTop + height + extra);
    }
    if (cutX) {
      const extra = paint || style.overflowX === "clip" ? margin * rect.scaleX : 0;
      left = Math.max(left, clipLeft - extra);
      right = Math.min(right, clipLeft + width + extra);
    }
  }
  return { left, right, top, bottom, contentTop: contentTop ?? top, contentBottom: contentBottom ?? bottom };
};
const insetPaint = (box, clip) => {
  if (/^circle\(0(?:px|%)?(?:[ )])/.test(clip))
    return { left: box.left, right: box.left, top: box.top, bottom: box.top };
  const inset = /^inset\((.*)\)$/.exec(clip)?.[1].split(" round ")[0].trim();
  if (inset) {
    const parts = [];
    let depth = 0, start = 0;
    for (let i = 0; i < inset.length; i += 1) {
      const char = inset[i];
      if (char === "(") depth += 1;
      else if (char === ")") depth -= 1;
      else if (char === " " && !depth) { if (i > start) parts.push(inset.slice(start, i)); start = i + 1; }
    }
    parts.push(inset.slice(start));
    const [top, right = top, bottom = top, left = right] = parts;
    const size = (edge, axis, scale = 1) => {
      if (/^[-.\d]+(px|%)?$/.test(edge)) return parseFloat(edge) * (edge.endsWith("%") ? axis / 100 : scale);
      return gapLength(CSSNumericValue.parse(edge), axis / scale) * scale;
    };
    try {
      return {
        top: box.top + size(top, box.height, box.scaleY), bottom: box.bottom - size(bottom, box.height, box.scaleY),
        left: box.left + size(left, box.width, box.scaleX), right: box.right - size(right, box.width, box.scaleX),
      };
    } catch { return box; }
  }
  return { left: -Infinity, right: Infinity, top: -Infinity, bottom: Infinity };
};
const clippedPart = (bounds, part) => {
  const inset = insetPaint(bounds, part.clipPath);
  return {
    left: Math.max(bounds.left ?? -Infinity, inset.left), right: Math.min(bounds.right ?? Infinity, inset.right),
    top: Math.max(bounds.top, inset.top), bottom: Math.min(bounds.bottom, inset.bottom),
  };
};
const borderRects = (box, clip, style) => {
  const edge = (side, start, end, direction, scale) => {
    const width = parseFloat(style[`border${side}Width`]) * (scale ?? 1);
    if (!width || !opaque(style[`border${side}Color`])) return [];
    const trim = direction > 0 ? Math.min : Math.max;
    return [{ ...clip, [end]: trim(clip[end], box[start] + direction * width) }];
  };
  return [
    ...edge("Top", "top", "bottom", 1, box.scaleY), ...edge("Bottom", "bottom", "top", -1, box.scaleY),
    ...edge("Left", "left", "right", 1, box.scaleX), ...edge("Right", "right", "left", -1, box.scaleX),
  ];
};
const svgRects = (svg, clip) => {
  const shapes = [...svg.children].filter((child) => child instanceof SVGGraphicsElement);
  if (shapes.some((shape) => !shape.matches("rect") || getComputedStyle(shape).stroke !== "none")) return [clip];
  return shapes.filter((shape) => {
    const s = getComputedStyle(shape);
    return alive(shape) && +s.fillOpacity > 0 && (s.fill.startsWith("url(") || opaque(s.fill));
  }).map((shape) => {
    const r = clippedPart(scaledBox(shape), getComputedStyle(shape));
    return { left: Math.max(clip.left, r.left), right: Math.min(clip.right, r.right), top: Math.max(clip.top, r.top), bottom: Math.min(clip.bottom, r.bottom) };
  });
};
const textFragments = (el, fallback, moving) => {
  const range = document.createRange();
  const walker = document.createTreeWalker(el, NodeFilter.SHOW_TEXT | NodeFilter.SHOW_ELEMENT);
  const fragments = [];
  const add = (rect, owner, start = rect.top, end = rect.bottom) => {
    if (end <= start) return;
    fragments.push({ left: rect.left, right: rect.right, top: start, bottom: end, owner });
  };
  for (let node = el; node; node = walker.nextNode()) {
    if (node.nodeType === Node.ELEMENT_NODE) {
      if (!alive(node) || framed.has(node)) continue;
      const parts = generatedText(node), inFlow = parts.filter((part) => !positionedPart(part));
      if (inFlow.length) {
        if (node === el) add(fallback, el, fallback.top, generatedBottom(el, fallback, inFlow));
        else if (getComputedStyle(node).display !== "inline") add(fallback, node);
        else {
          const clipped = clipBounds(node.getBoundingClientRect(), node, document.body, node, moving);
          if (clipped.top < clipped.bottom) add(clipped, node);
        }
      }
      for (const part of parts.filter(positionedPart)) {
        const box = partBounds(node, part);
        if (!box) return null;
        const clipped = clipBounds(clippedPart(box, part), node, document.body, box.owner, moving);
        if (clipped.top >= clipped.bottom || clipped.left >= clipped.right) continue;
        const owner = moving.contains(box.owner) && !(part.position === "fixed" && box.owner === moving) ? box.owner : null;
        add(clipped, owner);
      }
      continue;
    }
    if (!node.nodeValue.trim()) continue;
    let parent = node.parentElement;
    const style = getComputedStyle(parent);
    if (style.visibility !== "visible") continue;
    while (getComputedStyle(parent).display === "contents") parent = parent.parentElement;
    if (!alive(parent) || framed.has(parent)) continue;
    range.selectNodeContents(node);
    for (const r of range.getClientRects()) {
      if (r.width <= 0) continue;
      const clipped = clipBounds(r, node.parentElement, document.body, node.parentElement, moving);
      if (clipped.top < clipped.bottom && clipped.left < clipped.right) {
        add(clipped, parent, clipped.contentTop, clipped.contentBottom);
      }
    }
  }
  if (!fragments.length) add(fallback, el);
  return fragments;
};
const barPaint = memo((bar) => {
  const rect = scaledBox(bar);
  const style = getComputedStyle(bar), parent = bar.parentElement;
  const bounds = clippedPart(rect, style);
  const surface = clipBounds(bounds, parent, document.documentElement, style.position === "fixed" ? null : parent);
  const paint = new Set();
  const add = (box, parent, overflow, element, style, svg) => {
    const clip = clippedPart(box, style);
    const rects = visibleFill(element, style) ? [clip] : svg ? svgRects(element, clip) : borderRects(box, clip, style);
    for (const rect of rects) {
      const clipped = clipBounds(rect, parent, document.documentElement, overflow);
      if (clipped.top < clipped.bottom && clipped.left < clipped.right)
        paint.add({ ...clipped, element });
    }
  };
  for (const n of [bar, ...bar.querySelectorAll("*")]) {
    if (!alive(n) || framed.has(n)) continue;
    const style = getComputedStyle(n), svg = n.matches("svg");
    if (n !== bar && (svg || visibleFill(n, style) || hasBorder(style))) {
      const parent = /^(absolute|fixed)$/.test(style.position) ? n.offsetParent ?? holderOf(n, style) : n.parentElement;
      add(scaledBox(n), n.parentElement, parent, n, style, svg);
    }
    for (const part of generatedParts(n)) {
      if (!visibleFill(n, part) && !hasBorder(part)) continue;
      const bound = partBounds(n, part);
      if (bound?.left !== undefined) add(bound, n, bound.owner, n, part, false);
    }
  }
  const paints = alive(bar);
  const filled = paints && visibleFill(bar, style);
  const anchor = filled ? surface : { ...surface, top: surface.bottom };
  const borders = (paints ? borderRects(rect, surface, style) : [])
    .filter((box) => box.top < box.bottom && box.left < box.right)
    .map((box) => ({ ...box, element: bar }));
  const connected = [anchor, ...borders];
  for (const joined of connected) {
    for (const box of paint) {
      if (box.bottom < joined.top - 1 || box.top > joined.bottom + 1
        || box.right < joined.left - 1 || box.left > joined.right + 1) continue;
      connected.push(box);
      paint.delete(box);
    }
  }
  return { surface, filled, paint: connected.slice(1) };
});
const overlapsColumn = (box, column) => box.left <= column.right && box.right >= column.left;
const controlOf = (element) => element.closest(VIEW_CONTROLS);
const associatedControl = (control) => control?.control ?? control;
const bottomBarAt = (hit, el, mark, x, y) => {
  for (let n = hit; n && !n.contains(el); n = n.parentElement) {
    const s = getComputedStyle(n);
    if (n.matches("dialog,[role=dialog],:popover-open")) return null;
    if (n.matches(VIEW_CONTROLS)) continue;
    const fixed = s.position === "fixed" && n instanceof HTMLElement && !n.offsetParent;
    const scroller = fixed ? pageScroller : s.position === "sticky" && s.bottom !== "auto" ? stickyScroller(n) : null;
    if (!scroller?.contains(el)) continue;
    const r = n.getBoundingClientRect();
    const landmark = n.matches("nav,footer,[role=navigation],[role=contentinfo],[role=toolbar]");
    if (r.width <= r.height || (!landmark && r.width * 2 < scroller.clientWidth)) continue;
    if (controlOf(hit)?.contains(n)) continue;
    if (Math.abs(r.bottom - scrollerTop(scroller) - scroller.clientHeight) > 1) continue;
    const { surface, filled, paint } = barPaint(n);
    const visibleHit = alive(hit);
    if (s.backgroundImage === "none" && s.backdropFilter === "none" && rgb(s.backgroundColor)[3] === 0) {
      const visibleControls = [...n.querySelectorAll(VIEW_CONTROLS)].filter(shownOf);
      const controls = new Set(visibleControls.map(associatedControl));
      const backdrop = (box) => !controls.has(associatedControl(controlOf(box.element)))
        && box.left <= r.left + 1 && box.right >= r.right - 1 && box.top <= r.top + 1 && box.bottom >= r.bottom - 1;
      const overControl = visibleControls.some((control) => pointIn(control.getBoundingClientRect(), x, y));
      const independentPaint = !overControl && paint.some((box) => pointIn(box, x, y));
      if (visibleHit && controls.size === 1 && !independentPaint && !paint.some(backdrop)) continue;
    }
    const onSurface = filled && pointIn(surface, x, y);
    const edgeFor = (column) => paint.reduce(
      (edge, box) => overlapsColumn(box, column) ? Math.min(edge, box.top) : edge,
      filled && overlapsColumn(surface, column) ? surface.top : surface.bottom);
    const paintsHit = (onSurface && (s.backdropFilter !== "none" || !visibleHit))
      || paint.some((box) => pointIn(box, x, y));
    if (!onSurface && !paintsHit) {
      if (!visibleHit || (hit === n && pointIn(surface, x, y))) return { bar: n, clears: true, paintsHit: false };
      continue;
    }
    const travel = fixed ? Infinity : stickyTravel(n);
    return { bar: n, clears: scrollCanClearBar(el, mark, scroller, edgeFor, travel), paintsHit };
  }
  return null;
};
const textCoverAt = (hit, el, mark, x, y) => {
  let bottom = bottomBarAt(hit, el, mark, x, y);
  if (!bottom?.clears) return { hit, paintsHit: bottom?.paintsHit };
  const under = document.elementsFromPoint(x, y).find((under) => {
    if (bottom.bar.contains(under)) return false;
    if (el.contains(under)) { bottom = null; return true; }
    bottom = bottomBarAt(under, el, mark, x, y);
    return !bottom?.clears;
  });
  return { hit: under, paintsHit: bottom?.paintsHit };
};
const viewKinds = new Set([...controls, ...texts, ...[...document.querySelectorAll("img,video,canvas,svg")].filter((el) => shownOf(el) && !el.closest('[aria-hidden="true"]') && !el.closest(CONTROLS) && !el.parentElement.closest("svg"))]);
const viewCounts = new Map(), textKinds = new Set(texts);
const viewItems = [];
for (const el of document.body.querySelectorAll("*")) {
  if (!viewKinds.has(el)) continue;
  const key = name(el), index = viewCounts.get(key) || 0;
  viewCounts.set(key, index + 1);
  const b = el.getBoundingClientRect(), room = roomOf(el);
  const edges = [b.left < room.left - 1, b.top < room.top - 1, b.right > room.right + 1, b.bottom > room.bottom + 1];
  const cut = edges.findIndex(Boolean);
  const mark = (getComputedStyle(el).display.startsWith("inline") && el.getClientRects()[0]) || b;
  const x = (mark.left + mark.right) / 2, y = (mark.top + mark.bottom) / 2;
  const barText = textKinds.has(el) && !el.closest(VIEW_CONTROLS);
  let cover = null;
  if (x > room.left && x < room.right && y > room.top && y < room.bottom) {
    let hit = document.elementFromPoint(x, y);
    let layer = false;
    if (barText && hit && !el.contains(hit) && !hit.contains(el)) {
      const result = textCoverAt(hit, el, b, x, y);
      hit = result.hit;
      layer = !!result.paintsHit;
    }
    cover = !hit ? null : el.contains(hit) ? "" : hit.contains(el) ? null : name(hit);
    for (let n = cover ? hit : null; n && !layer && !n.contains(el); n = n.parentElement) {
      const r = n.getBoundingClientRect(), s = getComputedStyle(n);
      layer = pointIn(r, x, y) && coveringPaint(n, s);
    }
    if (layer && textKinds.has(el) && getComputedStyle(el).pointerEvents !== "none") {
      found.push({ rule: "covered-text", at: key, by: cover });
    }
  }
  const item = [key, index, Math.round(b.left), Math.round(b.top), Math.round(b.width), Math.round(b.height), cut < 0 ? "" : room.by[cut] || "the window", cover];
  if (barText && cover) item.push(true);
  viewItems.push(item);
}
const view = { window: [innerWidth, innerHeight], items: viewItems, coverRule: 1 };
const pinned = (el) => { for (let n = el; n && !pageBox(n); n = n.parentElement) if (getComputedStyle(n).position === "fixed") return true; return false; };
for (const menu of document.querySelectorAll("[role=menu],[role=listbox],[popover]")) {
  if (!shownOf(menu) || (menu.matches("[popover]") && !menu.matches(":popover-open"))) continue;
  const b = menu.getBoundingClientRect(), room = roomOf(menu);
  if (b.right <= room.left || b.left >= room.right || b.bottom <= room.top || b.top >= room.bottom) continue;
  const sides = [b.left < room.left - 1, b.top < room.top - 1, b.right > room.right + 1, b.bottom > room.bottom + 1];
  const side = sides.findIndex((cut, i) => cut && (room.of[i] ? /hidden|clip/.test(getComputedStyle(room.of[i])[i % 2 ? "overflowY" : "overflowX"]) : pinned(menu)));
  if (side >= 0) found.push({ rule: "clipped-menu", at: name(menu), by: room.by[side] || "the window" });
}
"""


def view_script() -> str:
    return _VIEW_JS
