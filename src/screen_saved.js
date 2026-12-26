(() => {
  const kept = window[Symbol.for("hard-eng")];
  const all = (storage) =>
    Object.keys(storage)
      .sort()
      .map((name) => [name, storage.getItem(name)]);
  return JSON.stringify({
    status: performance.getEntriesByType("navigation")[0]?.responseStatus ?? 0,
    origin: location.origin,
    open: kept.open,
    timer: Math.ceil(kept.timer?.() ?? 0),
    kept: JSON.stringify([all(localStorage), all(sessionStorage), kept.writes]),
  });
})();
