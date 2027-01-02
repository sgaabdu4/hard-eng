() => {
  // What the project writes keeps its words: controls, links, headings, labels, bars, code, drawings and icons. The rest is where data stands, such as a name in a row.
  const KEPT =
    "button, a, nav, pre, code, kbd, samp, math, label, legend, caption, dt, summary, h1, h2, h3, h4, h5, h6, th, option, select, textarea, header, footer, script, style, svg, [aria-hidden=true], [role=heading], [role=columnheader], [role=rowheader], [role=tooltip], [role=banner], [role=navigation], [role=contentinfo], [role=button], [role=tab], [role=link], [role=option], [role=switch], [role=checkbox], [role=radio], [role=combobox], [role=menuitem], [role=menuitemcheckbox], [role=menuitemradio]";
  // A font of icons draws a word as one sign. Only the first font counts: many plain stacks end in "Segoe UI Symbol".
  const ICONS = /icons?\b|symbols?\b|awesome/i;
  if (!document.body) return () => {};
  const walk = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
  const texts = [];
  while (walk.nextNode()) texts.push(walk.currentNode);
  // The measure names each element by its own words as they were, so a fault keeps the name of the page without long texts.
  const original = new WeakMap();
  const changed = [];
  for (const text of texts) {
    const words = text.nodeValue.trim();
    if (words.length < 2 || words.length > 40 || !/\p{L}/u.test(words) || /\d/.test(words))
      continue;
    const owner = text.parentElement;
    // An editor takes a change of its text as the person's own edit, and text that nobody sees, hidden or clear, is not judged.
    if (
      owner.closest(KEPT) ||
      owner.isContentEditable ||
      !owner.checkVisibility({ visibilityProperty: true, opacityProperty: true })
    )
      continue;
    // Text that keeps its own line breaks is code, such as a line of an editor drawn in spans.
    const style = getComputedStyle(owner);
    if (style.whiteSpace === "pre" || ICONS.test(style.fontFamily.split(",")[0])) continue;
    let long = words;
    while (long.length < 60) long += ` ${words}`;
    const [before, after] = [text.nodeValue.match(/^\s*/)[0], text.nodeValue.match(/\s*$/)[0]];
    original.set(text, text.nodeValue);
    changed.push([text, text.nodeValue]);
    text.nodeValue = `${before}${long}${after}`;
  }
  window[Symbol.for("hard-eng-long")] = original;
  // The page gets its own words back, so each later measure sees it as it is.
  return () => {
    for (const [text, value] of changed) text.nodeValue = value;
    delete window[Symbol.for("hard-eng-long")];
  };
};
