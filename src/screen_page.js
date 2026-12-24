(async (targets) => {
  const FRAME_PARTS = {
    header: "header, [role=banner]",
    nav: "nav, [role=navigation]",
    footer: "footer, [role=contentinfo]",
    aside: "aside, [role=complementary]",
  };
  const MAIN = "main, [role=main], dialog, [role=dialog]";
  const UNSEEN = "iframe, frame, object, embed, canvas, video, audio";
  const BUILD_ATTRIBUTES = /^(class|style|nonce|integrity|data-.*)$/;
  const digest = (text) => {
    let hash = 0xcbf29ce484222325n;
    for (const byte of new TextEncoder().encode(text)) {
      hash = BigInt.asUintN(64, (hash ^ BigInt(byte)) * 0x100000001b3n);
    }
    return hash.toString(16).padStart(16, "0");
  };
  const words = (text) => (text ?? "").replace(/\s+/g, " ").trim();
  const ownText = (element) =>
    words([...element.childNodes].filter((node) => node.nodeType === 3).map((node) => node.data).join(" "));
  const traits = (element) => {
    const named = ["id", "role", "name", "aria-label", "alt", "title", "placeholder", "href", "src"]
      .map((name) => element.getAttribute(name) ?? "");
    const all = [...named, ownText(element)];
    if (all.some(Boolean)) return all;
    const inside = words(element.textContent);
    return [inside || (element.getAttribute("class") ?? "")];
  };
  const label = (element) => {
    const tag = /^[a-z][a-z0-9-]{0,39}$/.test(element.localName) ? element.localName : "element";
    return `${tag}-${digest(JSON.stringify(traits(element)))}`;
  };
  const above = (element) => element.parentElement ?? element.getRootNode().host ?? null;

  const everyElement = [];
  const walk = (parent) => {
    for (const element of parent.children) {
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
  const isInMain = (element) => {
    for (let at = above(element); at; at = above(at)) {
      if (at.matches(MAIN)) return true;
    }
    return false;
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
        const count = (partCounts.get(kind) ?? 0) + 1;
        partCounts.set(kind, count);
        parts.set(at, count === 1 ? kind : `${kind}-${count}`);
        return parts.get(at);
      }
    }
    return "page";
  };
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

  const styleOf = (element, pseudo) => {
    const style = getComputedStyle(element, pseudo);
    if (pseudo && ["none", "normal"].includes(style.content)) return "";
    return [...style].map((name) => style.getPropertyValue(name)).join(";");
  };
  const look = (order) => (element) => {
    const box = element.getBoundingClientRect();
    const attributes = [...element.attributes]
      .filter(({ name }) => !BUILD_ATTRIBUTES.test(name))
      .map(({ name, value }) => [name, value])
      .sort();
    const styles = [null, "::before", "::after"].map((pseudo) => styleOf(element, pseudo));
    const size = [box.width, box.height];
    return [element.localName, order.get(above(element)), attributes, ownText(element), element.value, element.checked, size, styles];
  };
  const digestOf = async (elements) => {
    const order = new Map(elements.map((element, at) => [element, at]));
    const text = JSON.stringify(elements.map(look(order))).replaceAll(location.origin, "");
    const bytes = await crypto.subtle.digest("SHA-256", new TextEncoder().encode(text));
    return [...new Uint8Array(bytes)].map((byte) => byte.toString(16).padStart(2, "0")).join("");
  };
  const printOf = async (name, elements) => {
    if (/^(page|main)(-|$)/.test(name)) return "ownContent";
    if (elements.some((element) => element.matches(UNSEEN))) return "hidden";
    return { digest: await digestOf(elements) };
  };
  const partFacts = {};
  for (const [name, elements] of members) {
    const names = elements.map((element) => places.get(element).element);
    partFacts[name] = { print: await printOf(name, elements), elements: names };
  }

  const find = (path) => {
    let root = document;
    let element = null;
    for (const selector of [path].flat()) {
      element = root?.querySelector(selector) ?? null;
      root = element?.shadowRoot;
    }
    return places.get(element) ?? null;
  };
  const place = (target) => {
    const [first, ...inner] = target;
    const outer = find(first);
    if (!outer || inner.length === 0) return outer;
    return { part: outer.part, element: `${outer.element}-in-${digest(JSON.stringify(inner))}` };
  };

  const pageWidth = document.documentElement.clientWidth;
  const isShown = (element) => element.checkVisibility({ visibilityProperty: true, opacityProperty: true });
  const holdsWidth = (element) => {
    for (let at = above(element); at && at !== document.body && at !== document.documentElement; at = above(at)) {
      if (getComputedStyle(at).overflowX !== "visible") return true;
    }
    return false;
  };
  const past = (element) => {
    const box = element.getBoundingClientRect();
    if (box.width === 0 || box.height === 0 || box.right <= 0) return 0;
    return Math.round(box.right + scrollX - pageWidth);
  };
  const overflow = [];
  for (const element of everyElement) {
    if (!isShown(element)) continue;
    const parent = above(element);
    const edge = past(element);
    if (edge > 0 && !holdsWidth(element) && !(places.has(parent) && past(parent) >= edge)) {
      overflow.push({ ...places.get(element), pixels: edge });
      continue;
    }
    const style = getComputedStyle(element);
    const extra = element.scrollWidth - element.clientWidth;
    const isCut = style.overflowX === "visible" || style.overflowX === "hidden" || style.overflowX === "clip";
    if (extra > 1 && element.clientWidth > 1 && ownText(element) && isCut && style.textOverflow !== "ellipsis") {
      overflow.push({ ...places.get(element), pixels: extra });
    }
  }

  const CONTENT = "img, svg, canvas, video, iframe, input, select, textarea, button";
  const isContent = (element) => {
    if (element === document.body || !isShown(element)) return false;
    const box = element.getBoundingClientRect();
    return box.width > 0 && box.height > 0 && (element.matches(CONTENT) || ownText(element) !== "");
  };

  const visit = performance.getEntriesByType("navigation")[0];
  return JSON.stringify({
    status: visit?.responseStatus ?? 0,
    path: location.pathname + location.search,
    width: innerWidth,
    isBlank: !everyElement.some(isContent),
    look: await digestOf(everyElement.filter(isShown)),
    parts: partFacts,
    places: targets.map(place),
    overflow,
  });
})(TARGETS)
