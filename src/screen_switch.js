(tools) => {
  const {
    above,
    blame,
    box,
    isClear,
    isMovingNow,
    isShown,
    isOnScreen,
    judgeWidth,
    least,
    screen,
    CONTROLS,
  } = tools;
  /** The switch in the header or the menu bar that a step presses. One that opens a part is none. */
  const switchAt = (target) => {
    const label = target?.closest("label");
    const button = (label?.control ?? target)?.closest(
      "[aria-pressed], [role=switch], [role=radio], input[type=checkbox], input[type=radio]",
    );
    if (!button || button.matches("[aria-expanded], [aria-haspopup]")) return null;
    const control = label ?? button;
    if (control.closest("main, [role=main], article, aside, dialog, [role=dialog]")) return null;
    const holders = [];
    for (let at = above(control); at; at = above(at))
      if (at.matches("header, nav, [role=banner]")) holders.push(at);
    const bar = holders.at(-1);
    if (!bar) return null;
    const { width, height } = box(bar);
    if (width < innerWidth / 2 || height > innerHeight / 3) return null;
    return {
      control,
      bar,
      parts: partsOf(bar),
      tongue: tongue(),
      rolled: rolled(control),
      was: box(control),
      size: box(bar),
    };
  };
  /** Each element of the bar that a person can see and use or read, and its place. A folded menu cuts its own off. */
  const partsOf = (bar) =>
    new Map(
      [...bar.querySelectorAll("*")]
        .filter(
          (one) =>
            (one.matches(CONTROLS) || hasWords(one)) && isShown(one) && isOnScreen(box(one), one),
        )
        .map((one) => [one, box(one)]),
    );
  const hasWords = (element) =>
    [...element.childNodes].some((node) => node.nodeType === 3 && node.data.trim());
  /** True when `more` has a part that `less` lacks, above or below the row of the switch: a menu, a search field or a notice. */
  const hasPanel = (more, less, row) =>
    [...more].some(
      ([part, { top, bottom }]) => !less.has(part) && (bottom <= row.top || top >= row.bottom),
    );
  /** Another language has words of another length, and may turn the page around. */
  const tongue = () => {
    const root = document.documentElement;
    return `${root.lang} ${getComputedStyle(document.body).direction}`;
  };
  /** How far the boxes around the element are scrolled sideways. */
  const rolled = (element) => {
    let far = 0;
    for (let at = above(element); at; at = above(at)) far += at.scrollLeft;
    return far;
  };
  /** What a switch in the header keeps: its own place, the height of its bar and the width of the page. */
  const judgeSwitch = (
    { control, bar, parts, tongue: spoken, rolled: scrolled, was, size },
    hadScrollBar,
  ) => {
    judgeWidth(hadScrollBar);
    if (!isShown(bar) || isMovingNow(bar) || tongue() !== spoken) return;
    const now = box(bar);
    if (Math.abs(now.width - size.width) > 1) return;
    const rect = box(control);
    const shown = partsOf(bar);
    if (hasPanel(shown, parts, rect) || hasPanel(parts, shown, was)) return;
    const grown = Math.round(Math.abs(now.height - size.height));
    if (grown > 1) blame(bar, "barResized", grown);
    if (!isShown(control)) return;
    const roll = rolled(control) - scrolled;
    const [start, end] = [rect.left + roll - was.left, rect.right + roll - was.right];
    const far = Math.round(least(start, end, (start + end) / 2));
    if (far > 4) blame(control, "pressedShift", far);
  };
  const ground = (element) => {
    const { backgroundColor, backgroundImage } = getComputedStyle(element);
    return backgroundImage === "none" ? backgroundColor : null;
  };
  const grounds = () => ({
    root: ground(document.documentElement),
    body: ground(document.body),
  });
  /** With a colour of its own, the root element fills the window below a short body. */
  const judgeGround = (from) => {
    const now = grounds();
    if (!from.root || !from.body || !now.body || now.root !== from.root || isClear(now.root))
      return;
    const before = isClear(from.body) ? from.root : from.body;
    if (before !== now.root || isClear(now.body) || now.body === now.root) return;
    const gap = Math.round(innerHeight - box(document.body).bottom);
    if (
      gap > 4 &&
      document.elementFromPoint(innerWidth / 2, innerHeight - 2) === document.documentElement
    )
      screen("oldGround", gap);
  };
  return { switchAt, judgeSwitch, grounds, judgeGround };
};
