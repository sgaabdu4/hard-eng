(() => {
  const DEEP = 5;
  const MOST = 2000;
  const LONG = 10000;
  const KINDS = { SCRIPT: "script", STYLE: "stylesheet", LINK: "stylesheet", IMG: "image", IMAGE: "image", INPUT: "image" };
  const POLICIES = { script: "script", style: "stylesheet", img: "image", font: "font" };
  const kept = { objects: [], refused: [] };
  Object.defineProperty(window, Symbol.for("hard-eng"), { value: kept });
  let seed = 1;
  // Each opening of a page then gets the same values, in the same order.
  Math.random = () => {
    seed = (seed + 0x6d2b79f5) | 0;
    let mixed = Math.imul(seed ^ (seed >>> 15), 1 | seed);
    mixed = (mixed + Math.imul(mixed ^ (mixed >>> 7), 61 | mixed)) ^ mixed;
    return ((mixed ^ (mixed >>> 14)) >>> 0) / 4294967296;
  };
  let left = MOST;
  const text = (value, depth = 0) => {
    left -= 1;
    if (value instanceof Error) return `${value.name}: ${value.message}`;
    if (typeof value === "function") return "function";
    if (typeof value !== "object" || value === null) return typeof value === "string" ? JSON.stringify(value.slice(0, LONG)) : String(value);
    if (value instanceof Node) return value.nodeName;
    if (depth === DEEP || left < 0) return "...";
    const inner = (name) => {
      try {
        return `${name}:${text(value[name], depth + 1)}`;
      } catch {
        return `${name}:?`;
      }
    };
    return `{${Object.keys(value).sort().slice(0, Math.max(left, 0)).map(inner).join(",")}}`;
  };
  const isPlain = (value) => typeof value === "object" && value !== null && !(value instanceof Error);
  const keep = (values) => {
    left = MOST;
    if (values.some(isPlain) && kept.objects.length < MOST)
      kept.objects.push(values.map((value) => text(value)).join(" ").slice(0, LONG));
  };
  const refuse = (kind, address) => {
    if (kept.refused.length < MOST) kept.refused.push({ kind, address: address.slice(0, LONG) });
  };
  const addressOf = (element) => element.currentSrc || element.src || element.href;
  const failed = ({ target }) => {
    const kind = KINDS[String(target?.nodeName).toUpperCase()];
    if (!kind || (target.relList && !target.relList.contains("stylesheet"))) return;
    const address = addressOf(target);
    refuse(kind, typeof address === "string" && address !== "" ? address : "inline");
  };
  const forbidden = (event) => {
    // A page may ask if it can make code of a text, and catch the answer.
    if (event.disposition !== "enforce" || !/^(inline$|https?:)/.test(event.blockedURI)) return;
    refuse(POLICIES[event.effectiveDirective.split("-")[0]] ?? "data", event.blockedURI);
  };
  addEventListener("error", failed, { capture: true });
  addEventListener("securitypolicyviolation", forbidden, { capture: true });
  addEventListener("error", (event) => keep([event.error]));
  addEventListener("unhandledrejection", (event) => keep([event.reason]));
  const log = console.error;
  console.error = new Proxy(log, {
    apply(target, owner, values) {
      keep(values);
      return Reflect.apply(target, owner, values);
    },
  });
})();
