((asked) => {
  const [moment, from, to] = asked;
  const EDGE = 0.2;
  const NOISE = 4;
  const middle = (element) => {
    const rect = element.getBoundingClientRect();
    return [rect.left + rect.width / 2, rect.top + rect.height / 2];
  };
  const root = document.scrollingElement ?? document.documentElement;
  if (moment === "start") {
    const [taken, target] = [from, to].map((name) => document.querySelector(name));
    if (!taken || !target) return "null";
    taken.scrollIntoView({ block: "center", behavior: "instant" });
    const boxes = [];
    for (let at = taken.parentElement; at; at = at.parentElement)
      if (at.scrollHeight > at.clientHeight + 1) boxes.push(at);
    if (!boxes.includes(root)) boxes.push(root);
    window.hardEngDrag = boxes.map((box) => [box, box.scrollTop]);
    const points = [middle(taken), middle(target)];
    const isInView = ([x, y]) => x >= 0 && y >= 0 && x < innerWidth && y < innerHeight;
    return JSON.stringify(points.every(isInView) ? points : null);
  }
  /** Near the edge of a list a drag scrolls it on purpose. */
  const jumped = window.hardEngDrag.map(([box, before]) => {
    const rect = box.getBoundingClientRect();
    const [top, bottom] =
      box === root ? [0, innerHeight] : [Math.max(0, rect.top), Math.min(innerHeight, rect.bottom)];
    const near = (bottom - top) * EDGE;
    const isAtEdge = asked[2] < top + near || asked[2] > bottom - near;
    return isAtEdge ? 0 : Math.abs(box.scrollTop - before);
  });
  const most = Math.max(...jumped);
  return String(most > NOISE ? Math.round(most) : 0);
})(ASKED);
