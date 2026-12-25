((input) => {
  const { ways, to, names } = input;
  const find = (way) => document.querySelector(way);
  /** The part of an element that its scroll areas and the window let through. */
  const visible = (element) => {
    const box = element.getBoundingClientRect();
    let [left, top, right, bottom] = [0, 0, innerWidth, innerHeight];
    for (let at = element.parentElement; at && at !== document.documentElement; at = at.parentElement) {
      if (at === document.body || getComputedStyle(at).overflow === "visible") continue;
      const area = at.getBoundingClientRect();
      left = Math.max(left, area.left);
      top = Math.max(top, area.top);
      right = Math.min(right, area.right);
      bottom = Math.min(bottom, area.bottom);
    }
    const x = [Math.max(left, box.left), Math.min(right, box.right)];
    const y = [Math.max(top, box.top), Math.min(bottom, box.bottom)];
    const isEnough = ([from, end], size, area) => end - from > 0 && end - from >= Math.min(size, area / 2) - 1;
    const isShown = isEnough(x, box.width, right - left) && isEnough(y, box.height, bottom - top);
    return isShown ? [(x[0] + x[1]) / 2, (y[0] + y[1]) / 2] : null;
  };
  if (names) {
    const nameOf = (element) => {
      const text = element.getAttribute("aria-label") ?? element.getAttribute("alt") ?? element.innerText ?? element.textContent;
      const words = text.trim().replaceAll(/\s+/gu, " ");
      const start = [...words].slice(0, 40).join("");
      return words ? `${element.localName} ${JSON.stringify(start)}` : element.localName;
    };
    const found = names.map((way) => [way, find(way)]).filter(([, element]) => element);
    return JSON.stringify(Object.fromEntries(found.map(([way, element]) => [way, nameOf(element)])));
  }
  if (to) {
    const element = find(to);
    if (!element) return "false";
    const before = element.style.scrollMarginTop;
    element.style.scrollMarginTop = "120px";
    element.scrollIntoView({ block: "start", inline: "nearest", behavior: "instant" });
    element.style.scrollMarginTop = before;
    return JSON.stringify(visible(element) !== null);
  }
  const isHidden = (way) => {
    const element = find(way);
    if (!element) return false;
    const box = element.getBoundingClientRect();
    if (box.width === 0 || box.height === 0) return false;
    const middle = visible(element);
    const top = middle && document.elementFromPoint(...middle);
    return !top || !(element.contains(top) || top.contains(element));
  };
  return JSON.stringify(ways.filter(isHidden));
})
