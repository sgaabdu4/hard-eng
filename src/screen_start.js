(() => {
  const DEEP = 5;
  const MOST = 2000;
  const kept = [];
  Object.defineProperty(window, Symbol.for("hard-eng"), { value: kept });
  let left = MOST;
  const text = (value, depth = 0) => {
    left -= 1;
    if (value instanceof Error) return `${value.name}: ${value.message}`;
    if (typeof value === "function") return "function";
    if (typeof value !== "object" || value === null) return typeof value === "string" ? JSON.stringify(value) : String(value);
    if (value instanceof Node) return value.nodeName;
    if (depth === DEEP || left < 0) return "...";
    const inner = (name) => {
      try {
        return `${name}:${text(value[name], depth + 1)}`;
      } catch {
        return `${name}:?`;
      }
    };
    return `{${Object.keys(value).sort().map(inner).join(",")}}`;
  };
  const isPlain = (value) => typeof value === "object" && value !== null && !(value instanceof Error);
  const keep = (values) => {
    left = MOST;
    if (values.some(isPlain)) kept.push(values.map((value) => text(value)).join(" "));
  };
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
