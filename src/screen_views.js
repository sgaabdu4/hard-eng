(input) => {
  const { ways, to, names, cut, held } = input;
  const find = (way) => document.querySelector(way);
  /** The part of an element that its scroll areas and the window let through. */
  const visible = (element) => {
    const box = element.getBoundingClientRect();
    let [left, top, right, bottom] = [0, 0, innerWidth, innerHeight];
    for (
      let at = element.parentElement;
      at && at !== document.documentElement;
      at = at.parentElement
    ) {
      if (at === document.body || getComputedStyle(at).overflow === "visible") continue;
      const area = at.getBoundingClientRect();
      left = Math.max(left, area.left);
      top = Math.max(top, area.top);
      right = Math.min(right, area.right);
      bottom = Math.min(bottom, area.bottom);
    }
    const x = [Math.max(left, box.left), Math.min(right, box.right)];
    const y = [Math.max(top, box.top), Math.min(bottom, box.bottom)];
    const isEnough = ([from, end], size, area) =>
      end - from > 0 && end - from >= Math.min(size, area / 2) - 1;
    const isShown = isEnough(x, box.width, right - left) && isEnough(y, box.height, bottom - top);
    return isShown ? [(x[0] + x[1]) / 2, (y[0] + y[1]) / 2] : null;
  };
  if (cut) {
    /** Whether a scroll area hides a part of the element now. A picture of the whole page does not open such an area. */
    const isCut = (way) => {
      const box = find(way)?.getBoundingClientRect();
      if (!box) return false;
      for (
        let at = find(way).parentElement;
        at && at !== document.body && at !== document.documentElement;
        at = at.parentElement
      ) {
        const { overflowX, overflowY } = getComputedStyle(at);
        const area = at.getBoundingClientRect();
        const isDown = ["auto", "scroll"].includes(overflowY) && at.scrollHeight > at.clientHeight;
        const isAcross = ["auto", "scroll"].includes(overflowX) && at.scrollWidth > at.clientWidth;
        if (isDown && (box.top < area.top - 1 || box.bottom > area.bottom + 1)) return true;
        if (isAcross && (box.left < area.left - 1 || box.right > area.right + 1)) return true;
      }
      return false;
    };
    return JSON.stringify(cut.filter(isCut));
  }
  if (names || held) {
    const nameOf = (element) => {
      const text =
        element.getAttribute("aria-label") ??
        element.getAttribute("alt") ??
        element.innerText ??
        element.textContent;
      const words = text.trim().replaceAll(/\s+/gu, " ");
      const start = [...words].slice(0, 40).join("");
      return words ? `${element.localName} ${JSON.stringify(start)}` : element.localName;
    };
    if (held) {
      const all = [...(window[Symbol.for("hard-eng")]?.held ?? [])];
      const isOuter = (one) => !all.some((other) => other !== one && other.contains(one));
      return JSON.stringify(all.filter((one) => one.isConnected && isOuter(one)).map(nameOf));
    }
    const found = names.map((way) => [way, find(way)]).filter(([, element]) => element);
    return JSON.stringify(
      Object.fromEntries(found.map(([way, element]) => [way, nameOf(element)])),
    );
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
};
