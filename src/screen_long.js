() => {
  // What the project writes keeps its words: controls, links, headings, labels and bars. The rest is where data stands, such as a name in a row.
  const KEPT =
    "button, a, nav, label, h1, h2, h3, h4, h5, h6, th, option, select, textarea, header, footer, script, style, [role=button], [role=tab], [role=link], [role=menuitem], [aria-hidden=true]";
  const walk = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
  const texts = [];
  while (walk.nextNode()) texts.push(walk.currentNode);
  const changed = [];
  for (const text of texts) {
    const words = text.nodeValue.trim();
    if (words.length < 2 || words.length > 40 || !/\p{L}/u.test(words) || text.parentElement.closest(KEPT)) continue;
    let long = words;
    while (long.length < 60) long += ` ${words}`;
    changed.push([text, text.nodeValue]);
    text.nodeValue = long;
  }
  // The page gets its own words back, so each later measure sees it as it is.
  return () => {
    for (const [text, value] of changed) text.nodeValue = value;
  };
};
