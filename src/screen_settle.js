(async () => {
  const ROUNDS = 12;
  const FINISHING_ROUNDS = 6;
  const PARTS = [0, 0.25, 0.5, 0.75, 1];
  const twoFrames = () =>
    new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done)));
  const roots = () => {
    const all = [document];
    for (const root of all) {
      for (const element of root.querySelectorAll("*")) {
        if (element.shadowRoot) all.push(element.shadowRoot);
      }
    }
    return all;
  };
  // The parts that end hidden and are shown at another moment. A picture of them needs these words.
  const held = window[Symbol.for("hard-eng")]?.held ?? new Set();
  const isClock = (animation) => animation.timeline instanceof DocumentTimeline;
  const seen = ({ target, pseudoElement }) => {
    const style = getComputedStyle(target, pseudoElement);
    const box = target.getBoundingClientRect();
    const isEmpty = !pseudoElement && (box.width === 0 || box.height === 0);
    if (!target.checkVisibility() || style.visibility !== "visible" || isEmpty) return 0;
    const isOutside = box.right <= 0 || box.left >= innerWidth;
    return Number(style.opacity) * (isOutside ? 0.01 : 1);
  };
  const partsOf = (effect) => {
    const offsets = effect.getKeyframes().map((frame) => frame.computedOffset);
    return [...PARTS, ...offsets, ...offsets.map((offset) => 1 - offset)];
  };
  const holdAt = (animation, time) => {
    animation.pause();
    animation.currentTime = time;
    return seen(animation.effect);
  };
  const holdAtBest = (animation, times) => {
    let best = { time: times[0], seen: -1 };
    for (const time of times) {
      const found = holdAt(animation, time);
      if (found > best.seen) best = { time, seen: found };
    }
    holdAt(animation, best.time);
    return best.seen;
  };
  const clockTimes = (animation) => {
    const { delay, duration } = animation.effect.getComputedTiming();
    return partsOf(animation.effect).map(
      (part) => delay + Math.min(part, 0.999) * (Number(duration) || 0),
    );
  };
  const hold = (animation) => {
    const best = holdAtBest(animation, clockTimes(animation));
    if (best > 0 && !animation.effect.pseudoElement) held.add(animation.effect.target);
    return best;
  };
  const stopClock = (animation, round) => {
    const { endTime } = animation.effect.getComputedTiming();
    if (endTime === Infinity || animation.playbackRate === 0) {
      holdAtBest(animation, clockTimes(animation));
      return;
    }
    const isShownAtEnd = holdAt(animation, animation.playbackRate > 0 ? endTime : 0) > 0;
    const isFading = !(animation instanceof CSSTransition) && !isShownAtEnd;
    if (isFading && hold(animation) > 0) return;
    if (round < FINISHING_ROUNDS) animation.finish();
    else holdAtBest(animation, clockTimes(animation));
  };
  const asked = new WeakSet();
  const showEnded = (animation) => {
    asked.add(animation);
    if (hold(animation) === 0) animation.finish();
  };
  const showScrolled = (animation) => {
    asked.add(animation);
    if (seen(animation.effect) > 0) return;
    const times = partsOf(animation.effect).map((part) => CSS.percent(part * 100));
    if (holdAtBest(animation, times) === 0) animation.play();
  };

  await window[Symbol.for("hard-eng")]?.timersDone?.();
  const LOAD_TIME = 10000;
  const SEEK_TIME = 2000;
  const isAwaited = (image) => {
    if (image.loading !== "lazy" || image.complete) return true;
    const box = image.getBoundingClientRect();
    return (
      image.checkVisibility() &&
      box.bottom > 0 &&
      box.top < innerHeight &&
      box.right > 0 &&
      box.left < innerWidth
    );
  };
  const images = roots()
    .flatMap((root) => [...root.querySelectorAll("img")])
    .filter(isAwaited);
  // An image that cannot be shown is a failed request, which the page script tells.
  const loaded = Promise.all([
    document.fonts.ready,
    ...images.map((image) => image.decode().catch(() => {})),
  ]);
  const late = new Promise((done) => setTimeout(done, LOAD_TIME, "late"));
  if ((await Promise.race([loaded, late])) === "late") return "loading";
  // A page can show the place of a video, so its start counts only when it is reached.
  const started = roots()
    .flatMap((root) => [...root.querySelectorAll("video, audio")])
    .map((media) => {
      media.pause();
      if (media.readyState === 0 || media.currentTime === 0) return undefined;
      return new Promise((done) => {
        media.addEventListener("seeked", done, { once: true });
        media.currentTime = 0;
      });
    });
  await Promise.race([Promise.all(started), new Promise((done) => setTimeout(done, SEEK_TIME))]);
  await twoFrames();
  // A first heading or main button that an intro holds back is timed once, before the intro is finished.
  const kept = window[Symbol.for("hard-eng")];
  if (kept && !kept.lateViews) {
    kept.lateViews = new Map();
    const isHidden = (frame) => frame?.opacity === "0" || frame?.visibility === "hidden";
    const inFirstView = (element) => {
      const box = element.getBoundingClientRect();
      return element.checkVisibility() && box.width > 0 && box.height > 0 && box.top < innerHeight;
    };
    const first = ["h1", ":is(main, [role=main]) :is(button, a[href])"]
      .map((selector) => [...document.querySelectorAll(selector)].find(inFirstView))
      .filter(Boolean);
    for (const { effect, timeline } of document.getAnimations()) {
      if (!(timeline instanceof DocumentTimeline) || !effect?.target || effect.pseudoElement)
        continue;
      const { delay, duration, endTime, fill } = effect.getComputedTiming();
      const frames = effect.getKeyframes();
      const isHeld = delay <= 0 || fill === "backwards" || fill === "both";
      if (endTime === Infinity || !isHeld || !isHidden(frames[0])) continue;
      let last = 0;
      while (isHidden(frames[last + 1])) last += 1;
      const shownAt = delay + frames[last].computedOffset * duration;
      if (shownAt <= 3000) continue;
      for (const element of first.filter((one) => effect.target.contains(one)))
        kept.lateViews.set(element, Math.max(shownAt, kept.lateViews.get(element) ?? 0));
    }
  }
  for (let round = 0; round < ROUNDS; round += 1) {
    const all = roots()
      .flatMap((root) => root.getAnimations())
      .filter((animation) => animation.effect?.target && animation.timeline);
    const moving = new Set(
      all.filter((animation) => isClock(animation) && animation.playState === "running"),
    );
    const scrolled = new Set(
      all.filter(
        (animation) =>
          !isClock(animation) && animation.playState !== "paused" && !asked.has(animation),
      ),
    );
    const isEnded = (animation) =>
      animation.playState === "finished" && animation.playbackRate !== 0;
    const ended = all.filter(
      (animation) =>
        isClock(animation) &&
        isEnded(animation) &&
        !asked.has(animation) &&
        seen(animation.effect) === 0,
    );
    if (moving.size + scrolled.size + ended.length === 0) return "still";
    for (const animation of moving) stopClock(animation, round);
    for (const animation of ended) showEnded(animation);
    for (const animation of scrolled) showScrolled(animation);
    await twoFrames();
  }
  return "moving";
})();
