((needs) => {
  const kept = window[Symbol.for("hard-eng")];
  if (!kept || !document.body)
    return JSON.stringify({
      isReady: false,
      errors: [],
      seen: [],
      broken: [],
      wide: 0,
      asked: [],
      hasBadDate: false,
    });
  const UNDRAWN = "script, style, template, noscript, link, meta";
  // The words that a date or a number shows when the engine cannot read it.
  const BROKEN = /(^|[^\p{L}\p{N}])(Invalid Date|NaN)($|[^\p{L}\p{N}])/u;
  const broken = [];
  const walk = (parent, start) => {
    [...parent.children].forEach((element, at) => {
      if (element.matches(UNDRAWN)) return;
      const tag = /^[a-z][a-z0-9-]{0,39}$/.test(element.localName) ? element.localName : "*";
      const way = `${start} > ${tag}:nth-child(${at + 1})`;
      if (element.checkVisibility({ visibilityProperty: true, opacityProperty: true })) {
        kept.seen.add(way);
        const own = [...element.childNodes]
          .filter((node) => node.nodeType === Node.TEXT_NODE)
          .map((node) => node.data);
        if (BROKEN.test(own.join(" "))) broken.push(way);
      }
      if (element.shadowRoot) walk(element.shadowRoot, way);
      walk(element, way);
    });
  };
  walk(document.body, "body");
  const isThere = (selector) => {
    try {
      return (
        document.querySelector(selector)?.checkVisibility({ visibilityProperty: true }) ?? false
      );
    } catch {
      // The tool of the other pass knows more ways to name an element.
      return true;
    }
  };
  const areFontsIn = document.fonts.status === "loaded";
  return JSON.stringify({
    isReady: document.readyState === "complete" && areFontsIn && needs.every(isThere),
    errors: [...kept.errors],
    seen: [...kept.seen],
    broken,
    wide: Math.max(0, document.documentElement.scrollWidth - innerWidth),
    asked: [...kept.asked],
    hasBadDate: kept.hasBadDate,
  });
})(NEEDS);
