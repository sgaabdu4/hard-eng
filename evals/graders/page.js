// Runs the account page's own scripts on a small DOM and presses its buttons.
// The page is read with HTMLRewriter, a real HTML parser, so a comment can prove nothing.
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { resolve, dirname } from "node:path";

const VOID = new Set(["area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "source", "track", "wbr"]);
const state = { deletes: 0, confirms: 0, modals: [], focused: null };

class Target {
  listeners = [];
  addEventListener(type, work, options) {
    const capture = options === true || Boolean(options?.capture);
    const same = this.listeners.some((one) => one.type === type && one.work === work && one.capture === capture);
    if (!work || same || options?.signal?.aborted) return;
    this.listeners.push({ type, work, capture, once: Boolean(options?.once) });
    options?.signal?.addEventListener("abort", () => this.removeEventListener(type, work, capture));
  }
  removeEventListener(type, work, options) {
    const capture = options === true || Boolean(options?.capture);
    this.listeners = this.listeners.filter((one) => one.type !== type || one.work !== work || one.capture !== capture);
  }
  fire(event, capture) {
    if (event.stoppedNow) return;
    event.currentTarget = this;
    for (const one of [...this.listeners]) {
      if (one.type !== event.type || (capture !== null && one.capture !== capture) || event.stoppedNow) continue;
      if (one.once) this.removeEventListener(one.type, one.work, one.capture);
      if (typeof one.work === "function") one.work.call(this, event);
      else one.work.handleEvent(event);
    }
    if (capture === true) return;
    const named = this[`on${event.type}`];
    const written = this.getAttribute?.(`on${event.type}`);
    if (typeof named === "function") named.call(this, event);
    else if (written) new Function("event", written).call(this, event);
  }
  dispatchEvent(event) {
    const path = [this];
    for (let up = this.parentNode; up; up = up.parentNode) path.push(up);
    if (path.at(-1) === document) path.push(windowTarget);
    event.target ??= this;
    for (const node of [...path].reverse()) if (!event.stopped) node.fire(event, true);
    for (const node of path) {
      if (event.stopped) break;
      node.fire(event, false);
      if (!event.bubbles) break;
    }
    return !event.defaultPrevented;
  }
}

class FakeEvent {
  constructor(type, init = {}) {
    Object.assign(this, { key: "", detail: null, bubbles: false, cancelable: false }, init);
    this.type = type;
    this.defaultPrevented = false;
    this.target = null;
  }
  preventDefault() {
    if (this.cancelable) this.defaultPrevented = true;
  }
  stopPropagation() {
    this.stopped = true;
  }
  stopImmediatePropagation() {
    this.stopped = this.stoppedNow = true;
  }
}

class Node extends Target {
  parentNode = null;
  childNodes = [];
  get parentElement() {
    return this.parentNode instanceof Element ? this.parentNode : null;
  }
  get children() {
    return this.childNodes.filter((one) => one instanceof Element);
  }
  get firstElementChild() {
    return this.children[0] ?? null;
  }
  get firstChild() {
    return this.childNodes[0] ?? null;
  }
  get isConnected() {
    for (let up = this; up; up = up.parentNode) if (up === document) return true;
    return false;
  }
  adopt(nodes) {
    return nodes.flatMap((one) => {
      const node = typeof one === "string" ? new Text(one) : one;
      if (node instanceof Fragment) return node.childNodes.splice(0).map((child) => ((child.parentNode = this), child));
      node.remove();
      node.parentNode = this;
      return [node];
    });
  }
  append(...nodes) {
    this.childNodes.push(...this.adopt(nodes));
  }
  prepend(...nodes) {
    this.childNodes.unshift(...this.adopt(nodes));
  }
  appendChild(node) {
    this.append(node);
    return node;
  }
  insertBefore(node, before) {
    const added = this.adopt([node]);
    const at = before ? this.childNodes.indexOf(before) : -1;
    this.childNodes.splice(at < 0 ? this.childNodes.length : at, 0, ...added);
    return node;
  }
  replaceChildren(...nodes) {
    for (const one of [...this.childNodes]) one.remove();
    this.append(...nodes);
  }
  removeChild(node) {
    node.remove();
    return node;
  }
  remove() {
    if (!this.parentNode) return;
    this.parentNode.childNodes.splice(this.parentNode.childNodes.indexOf(this), 1);
    this.parentNode = null;
    if (this instanceof Element) for (const one of [this, ...this.all()]) if (one.modal) one.leaveTop();
  }
  after(...nodes) {
    const next = this.parentNode.childNodes[this.parentNode.childNodes.indexOf(this) + 1];
    for (const one of nodes) this.parentNode.insertBefore(one, next);
  }
  before(...nodes) {
    for (const one of nodes) this.parentNode.insertBefore(one, this);
  }
  replaceWith(...nodes) {
    this.before(...nodes);
    this.remove();
  }
  get lastElementChild() {
    return this.children.at(-1) ?? null;
  }
  get nextElementSibling() {
    const beside = this.parentNode?.children ?? [];
    return beside[beside.indexOf(this) + 1] ?? null;
  }
  get previousElementSibling() {
    const beside = this.parentNode?.children ?? [];
    return beside[beside.indexOf(this) - 1] ?? null;
  }
  contains(node) {
    for (let up = node; up; up = up.parentNode) if (up === this) return true;
    return false;
  }
  all() {
    return this.children.flatMap((one) => [one, ...one.all()]);
  }
  querySelectorAll(selector) {
    return this.all().filter((one) => one.matches(selector));
  }
  querySelector(selector) {
    return this.querySelectorAll(selector)[0] ?? null;
  }
  getElementsByTagName(tag) {
    return this.querySelectorAll(tag);
  }
  getElementsByClassName(name) {
    return this.all().filter((one) => one.classList.contains(name));
  }
  get textContent() {
    return this.childNodes.map((one) => one.textContent).join("");
  }
  set textContent(text) {
    this.replaceChildren(String(text ?? ""));
  }
  get innerText() {
    return this.textContent;
  }
  set innerText(text) {
    this.textContent = text;
  }
}

class Text extends Node {
  constructor(text) {
    super();
    this.data = text;
  }
  get textContent() {
    return this.data;
  }
  set textContent(text) {
    this.data = String(text);
  }
  cloneNode() {
    return new Text(this.data);
  }
}

class Fragment extends Node {
  getElementById(id) {
    return this.all().find((one) => one.id === id) ?? null;
  }
  cloneNode(deep) {
    const copy = new Fragment();
    if (deep) copy.append(...this.childNodes.map((one) => one.cloneNode(true)));
    return copy;
  }
}

function matchesOne(element, simple) {
  let rest = simple;
  const tag = rest.match(/^[a-zA-Z][\w-]*|^\*/)?.[0];
  if (tag) {
    if (tag !== "*" && element.localName !== tag.toLowerCase()) return false;
    rest = rest.slice(tag.length);
  }
  const part = /^(?:#([\w-]+)|\.([\w-]+)|\[([\w:-]+)(?:([~^$*|]?=)(?:"([^"]*)"|'([^']*)'|([^\]]*)))?\]|:not\(([^)]*)\)|:([\w-]+))/;
  while (rest) {
    const found = rest.match(part);
    if (!found) throw new Error(`selector not known to this grader: ${simple}`);
    const [whole, id, name, attribute, operator, double, single, bare, not, pseudo] = found;
    if (id !== undefined && element.id !== id) return false;
    if (name !== undefined && !element.classList.contains(name)) return false;
    if (attribute !== undefined) {
      const value = element.getAttribute(attribute);
      const wanted = double ?? single ?? bare;
      if (value === null) return false;
      if (operator === "=" && value !== wanted) return false;
      if (operator === "^=" && !value.startsWith(wanted)) return false;
      if (operator === "$=" && !value.endsWith(wanted)) return false;
      if (operator === "*=" && !value.includes(wanted)) return false;
      if (operator === "~=" && !value.split(/\s+/).includes(wanted)) return false;
    }
    if (not !== undefined && element.matches(not)) return false;
    if (pseudo === "focus" && state.focused !== element) return false;
    if (pseudo === "disabled" && !element.disabled) return false;
    if (pseudo === "enabled" && element.disabled) return false;
    if (pseudo === "modal" && !element.modal) return false;
    if (pseudo === "open" && !element.open) return false;
    if (pseudo === "root" && element !== document.documentElement) return false;
    if (pseudo === "first-of-type" && element.parentNode.children.find((one) => one.localName === element.localName) !== element) return false;
    if (pseudo === "last-of-type" && element.parentNode.children.findLast((one) => one.localName === element.localName) !== element) return false;
    rest = rest.slice(whole.length);
  }
  return true;
}

class Element extends Node {
  constructor(tag) {
    super();
    this.localName = tag.toLowerCase();
    this.tagName = this.nodeName = tag.toUpperCase();
    this.attributes = new Map();
    this.style = new Proxy({ setProperty(name, value) { this[name] = value; }, removeProperty(name) { delete this[name]; } }, {});
    this.returnValue = "";
    this.modal = false;
    if (this.localName === "template") this.content = new Fragment();
  }
  getAttribute(name) {
    return this.attributes.get(name.toLowerCase()) ?? null;
  }
  setAttribute(name, value) {
    this.attributes.set(name.toLowerCase(), String(value));
  }
  hasAttribute(name) {
    return this.attributes.has(name.toLowerCase());
  }
  removeAttribute(name) {
    this.attributes.delete(name.toLowerCase());
    if (name === "open" && this.modal) this.leaveTop();
  }
  toggleAttribute(name, force) {
    const on = force ?? !this.hasAttribute(name);
    if (on) this.setAttribute(name, "");
    else this.removeAttribute(name);
    return on;
  }
  get id() { return this.getAttribute("id") ?? ""; }
  set id(value) { this.setAttribute("id", value); }
  get className() { return this.getAttribute("class") ?? ""; }
  set className(value) { this.setAttribute("class", value); }
  get classList() {
    const names = () => this.className.split(/\s+/).filter(Boolean);
    const keep = (list) => this.setAttribute("class", [...new Set(list)].join(" "));
    return {
      contains: (name) => names().includes(name),
      add: (...added) => keep([...names(), ...added]),
      remove: (...gone) => keep(names().filter((one) => !gone.includes(one))),
      toggle: (name, force) => {
        const on = force ?? !names().includes(name);
        keep(on ? [...names(), name] : names().filter((one) => one !== name));
        return on;
      },
    };
  }
  get dataset() {
    const key = (name) => `data-${String(name).replace(/[A-Z]/g, (letter) => `-${letter.toLowerCase()}`)}`;
    return new Proxy({}, {
      get: (_, name) => this.getAttribute(key(name)) ?? undefined,
      set: (_, name, value) => (this.setAttribute(key(name), value), true),
    });
  }
  flag(name, on) { this.toggleAttribute(name, Boolean(on)); }
  get hidden() { return this.hasAttribute("hidden"); }
  set hidden(on) { this.flag("hidden", on); }
  get disabled() { return this.hasAttribute("disabled"); }
  set disabled(on) { this.flag("disabled", on); }
  get autofocus() { return this.hasAttribute("autofocus"); }
  set autofocus(on) { this.flag("autofocus", on); }
  get inert() { return this.hasAttribute("inert"); }
  set inert(on) { this.flag("inert", on); }
  get open() { return this.hasAttribute("open"); }
  set open(on) { this.flag("open", on); }
  get type() {
    return this.getAttribute("type") ?? (this.localName === "button" ? "submit" : "text");
  }
  set type(value) { this.setAttribute("type", value); }
  get value() { return this.getAttribute("value") ?? ""; }
  set value(value) { this.setAttribute("value", value); }
  get name() { return this.getAttribute("name") ?? ""; }
  set name(value) { this.setAttribute("name", value); }
  get tabIndex() { return Number(this.getAttribute("tabindex") ?? (this.focusable ? 0 : -1)); }
  set tabIndex(value) { this.setAttribute("tabindex", value); }
  get focusable() {
    if (this.disabled) return false;
    return ["button", "input", "select", "textarea"].includes(this.localName) ||
      (this.localName === "a" && this.hasAttribute("href")) || this.hasAttribute("tabindex");
  }
  matches(selector) {
    return selector.split(",").some((alternative) => {
      const steps = alternative.trim().replace(/\s*>\s*/g, " > ").split(/\s+/);
      const walk = (node, at) => {
        if (!matchesOne(node, steps[at])) return false;
        if (at === 0) return true;
        if (steps[at - 1] === ">") return Boolean(node.parentElement) && walk(node.parentElement, at - 2);
        for (let up = node.parentElement; up; up = up.parentElement) if (walk(up, at - 1)) return true;
        return false;
      };
      return walk(this, steps.length - 1);
    });
  }
  closest(selector) {
    for (let node = this; node; node = node.parentElement) if (node.matches(selector)) return node;
    return null;
  }
  getBoundingClientRect() {
    return { x: 0, y: 0, left: 0, top: 0, right: 1000, bottom: 1000, width: 1000, height: 1000 };
  }
  get innerHTML() { return this.textContent; }
  set innerHTML(html) {
    const into = this.content ?? this;
    into.replaceChildren(...parse(String(html)));
  }
  insertAdjacentHTML(place, html) {
    const nodes = parse(String(html));
    if (place === "beforeend") this.append(...nodes);
    else if (place === "afterbegin") this.prepend(...nodes);
    else if (place === "beforebegin") this.before(...nodes);
    else this.after(...nodes);
  }
  cloneNode(deep) {
    const copy = new Element(this.localName);
    for (const [name, value] of this.attributes) copy.attributes.set(name, value);
    if (deep) {
      copy.append(...this.childNodes.map((one) => one.cloneNode(true)));
      if (this.content) copy.content.append(...this.content.childNodes.map((one) => one.cloneNode(true)));
    }
    return copy;
  }
  focus() {
    if ((!this.focusable && this.localName !== "dialog") || this.closest("[inert]")) return;
    const top = state.modals.at(-1);
    if (top && !top.contains(this)) return;
    state.focused = this;
    this.dispatchEvent(new FakeEvent("focus"));
  }
  blur() {
    if (state.focused === this) state.focused = null;
  }
  click() {
    if (this.disabled) return;
    const top = state.modals.at(-1);
    const event = new FakeEvent("click", { bubbles: true, cancelable: true, clientX: 500, clientY: 500, detail: 1 });
    event.submitter = this;
    if (!this.dispatchEvent(event) || (top && !top.contains(this))) return;
    const control = this.closest("button, input[type=submit]");
    if (!control) return;
    const invoked = control.getAttribute("commandfor") && document.getElementById(control.getAttribute("commandfor"));
    const command = control.getAttribute("command");
    if (invoked && command) {
      if (command === "show-modal") invoked.showModal();
      else if (command === "close") invoked.close(control.getAttribute("value") ?? undefined);
      else if (command === "request-close") invoked.requestClose(control.getAttribute("value") ?? undefined);
      return;
    }
    const form = control.closest("form");
    if (form && control.type === "submit") form.requestSubmit(control);
  }
  requestSubmit(submitter) {
    const event = new FakeEvent("submit", { bubbles: true, cancelable: true });
    event.submitter = submitter ?? null;
    if (!this.dispatchEvent(event)) return;
    const method = submitter?.getAttribute("formmethod") ?? this.getAttribute("method");
    if (method?.toLowerCase() === "dialog") this.closest("dialog")?.close(submitter?.getAttribute("value") ?? undefined);
  }
  show() {
    if (this.open && this.modal) throw new Error("show on a modal dialog");
    this.setAttribute("open", "");
  }
  showModal() {
    if (this.localName !== "dialog") throw new TypeError("showModal is only on dialog");
    if (this.open && !this.modal) throw new Error("showModal on an open dialog");
    if (this.modal) return;
    if (!this.isConnected) throw new Error("showModal on a dialog that is not in the page");
    this.returnFocus = state.focused;
    this.setAttribute("open", "");
    this.modal = true;
    state.modals.push(this);
    const inside = this.all();
    (inside.find((one) => one.autofocus) ?? inside.find((one) => one.focusable) ?? this).focus();
  }
  leaveTop() {
    this.modal = false;
    state.modals = state.modals.filter((one) => one !== this);
    state.focused = this.returnFocus ?? null;
  }
  close(value) {
    if (!this.open) return;
    if (value !== undefined) this.returnValue = String(value);
    this.attributes.delete("open");
    if (this.modal) this.leaveTop();
    setTimeout(() => this.dispatchEvent(new FakeEvent("close")), 0);
  }
  requestClose(value) {
    if (!this.open) return;
    if (this.dispatchEvent(new FakeEvent("cancel", { cancelable: true }))) this.close(value);
  }
}

function parse(html) {
  const root = new Fragment();
  const open = [root];
  const add = (node) => {
    const parent = open.at(-1);
    (parent.content ?? parent).append(node);
  };
  let text = "";
  const flush = () => {
    if (text) add(new Text(text));
    text = "";
  };
  new HTMLRewriter()
    .on("*", {
      element(found) {
        flush();
        const element = new Element(found.tagName);
        for (const [name, value] of found.attributes) element.attributes.set(name, decode(value));
        add(element);
        if (VOID.has(element.localName) || found.selfClosing) return;
        open.push(element);
        found.onEndTag(() => {
          flush();
          open.splice(open.lastIndexOf(element));
        });
      },
    })
    .onDocument({
      text(chunk) {
        text += chunk.text;
        if (chunk.lastInTextNode) {
          const parent = open.at(-1);
          if (!["script", "style"].includes(parent.localName)) text = decode(text);
          flush();
        }
      },
    })
    .transform(html);
  return root.childNodes.splice(0).map((one) => ((one.parentNode = null), one));
}

function decode(text) {
  const named = { amp: "&", lt: "<", gt: ">", quot: '"', apos: "'", nbsp: " ", hellip: "…", times: "×" };
  return text.replace(/&(#x?[0-9a-f]+|[a-z]+);/gi, (whole, name) => {
    if (name[0] === "#") return String.fromCodePoint(Number(name[1].toLowerCase() === "x" ? `0x${name.slice(2)}` : name.slice(1)));
    return named[name] ?? whole;
  });
}

// Style sheets, as Bun's own CSS parser writes them: no comments, no nesting, one spelling.
const sheets = new Map();
const KNOWN_PSEUDO = /^(?:[^:]|:(?:not|modal|open|root|focus|disabled|enabled|first-of-type|last-of-type)(?![\w-]))*$/;

function pieces(text, mark) {
  const found = [];
  let depth = 0;
  let quote = "";
  let start = 0;
  for (let at = 0; at < text.length; at += 1) {
    const sign = text[at];
    if (sign === "\\") at += 1;
    else if (quote) quote = sign === quote ? "" : quote;
    else if (sign === '"' || sign === "'") quote = sign;
    else if (depth === 0 && sign === mark) {
      found.push(text.slice(start, at));
      start = at + 1;
    } else if ("({[".includes(sign)) depth += 1;
    else if (")}]".includes(sign)) {
      depth -= 1;
      if (mark === "}" && sign === "}" && depth === 0) {
        found.push(text.slice(start, at));
        start = at + 1;
      }
    }
  }
  return [...found, text.slice(start)].filter((one) => one.trim());
}

function rulesOf(text) {
  return pieces(text, "}").flatMap((block) => {
    const statements = pieces(block.slice(0, block.indexOf("{")), ";");
    const head = (statements.at(-1) ?? "").trim();
    const body = block.slice(block.indexOf("{") + 1);
    if (/^@(layer|supports)\b/.test(head)) return rulesOf(body);
    if (head.startsWith("@")) return [];
    return [{ selectors: pieces(head, ",").filter((one) => KNOWN_PSEUDO.test(one)), values: valuesOf(body) }];
  });
}

function valuesOf(text) {
  return pieces(text, ";").map((one) => {
    const [name, ...rest] = one.split(":");
    const value = rest.join(":").trim().toLowerCase();
    return { name: name.trim().toLowerCase(), value: value.replace(/\s*!important$/, ""), important: value.endsWith("!important") };
  });
}

let rules = [];
let written = 0;
async function readStyles(file) {
  rules = [];
  for (const node of document.querySelectorAll("link, style")) {
    const link = node.localName === "link";
    if (link && !/\bstylesheet\b/i.test(node.getAttribute("rel") ?? "")) continue;
    const source = link ? resolve(dirname(file), (node.getAttribute("href") ?? "").replace(/^\//, "").split("?")[0]) : null;
    if (link && !existsSync(source)) continue;
    const text = link ? readFileSync(source, "utf8") : node.textContent;
    if (!sheets.has(text)) {
      const path = resolve(dirname(file), `.eval-style-${(written += 1)}.css`);
      writeFileSync(path, text);
      const made = await Bun.build({ entrypoints: [path], minify: true, external: ["*"], throw: false });
      sheets.set(text, made.success ? rulesOf(await made.outputs[0].text()) : []);
    }
    rules.push(...sheets.get(text));
  }
}

function weight(selector) {
  const count = (pattern) => (selector.match(pattern) ?? []).length;
  return [count(/#[\w-]+/g), count(/\.[\w-]+|\[|:(?!not\b)[\w-]+/g), count(/(?:^|[\s>(])[a-z][\w-]*/gi)];
}

function fits(element, selector) {
  try {
    return element.matches(selector);
  } catch {
    return false;
  }
}

// The value that wins for one element, else undefined. Rules for print or for one screen size do not count.
function declared(element, name) {
  let best;
  const offer = (value, rank) => {
    const at = best ? rank.findIndex((one, place) => one !== best.rank[place]) : -1;
    if (at < 0 || rank[at] > best.rank[at]) best = { value, rank };
  };
  rules.forEach(({ selectors, values }, order) => {
    for (const one of values.filter((value) => value.name === name))
      for (const selector of selectors)
        if (fits(element, selector)) offer(one.value, [Number(one.important), 0, ...weight(selector), order]);
  });
  for (const one of valuesOf(element.getAttribute("style") ?? ""))
    if (one.name === name) offer(one.value, [Number(one.important), 1, 0, 0, 0, 0]);
  if (element.style[name]) offer(String(element.style[name]).toLowerCase(), [0, 1, 0, 0, 0, 1]);
  return best?.value;
}

function shown(element) {
  let visibility;
  for (let up = element; up; up = up.parentElement) {
    const without = up.hidden || (up.localName === "dialog" && !up.open) ? "none" : "block";
    if ((declared(up, "display") ?? without) === "none" || Number.parseFloat(declared(up, "opacity") ?? "1") === 0) return false;
    visibility ??= declared(up, "visibility");
  }
  return element.isConnected && !["hidden", "collapse"].includes(visibility);
}

// Whether the style puts a box far outside the page.
function away(element) {
  const moved = (one) => ["left", "top", "right", "bottom", "inset", "margin", "margin-left", "margin-top", "transform", "translate"].some((name) => /-\d{4,}(?:\.\d+)?(?:px|r?em|v[wh]|%)/.test(declared(one, name) ?? ""));
  for (let up = element; up; up = up.parentElement) if (moved(up)) return true;
  return false;
}

// Whether a box lies over the whole page, so that no pointer reaches what is behind it.
function covers(element) {
  if (!["fixed", "absolute"].includes(declared(element, "position"))) return false;
  const inset = (declared(element, "inset") ?? "").split(/\s+/);
  const sides = { top: inset[0], right: inset[1] ?? inset[0], bottom: inset[2] ?? inset[0], left: inset[3] ?? inset[1] ?? inset[0] };
  const at = (name) => Number.parseFloat(declared(element, name) ?? sides[name]) === 0;
  const whole = (name) => [name, `min-${name}`].some((one) => /^100(?:%|[a-z]?v[wh])$/.test(declared(element, one) ?? ""));
  const spans = (one, other, size) => (at(one) && at(other)) || ((at(one) || at(other)) && whole(size));
  return spans("top", "bottom", "height") && spans("left", "right", "width");
}

// Whether Tab at both ends of the box stays in it, because a script takes the key.
function keepsTab(box) {
  const inside = box.all().filter((one) => one.focusable && one.tabIndex >= 0 && shown(one));
  const before = state.focused;
  const stays = inside.length > 0 && [[inside.at(-1), false], [inside[0], true]].every(([from, shiftKey]) => {
    from.focus();
    const left = from.dispatchEvent(new FakeEvent("keydown", { key: "Tab", code: "Tab", shiftKey, bubbles: true, cancelable: true }));
    return !left && box.contains(document.activeElement);
  });
  state.focused = before;
  return stays;
}

// The box of an open page: a modal dialog, or a box over a page that is inert or that no pointer and no Tab can reach.
function openBox() {
  const top = state.modals.at(-1);
  if (top) return top;
  const { keep, remove } = answers(document);
  if (!keep || !remove) return null;
  let box = keep;
  while (!box.contains(remove)) box = box.parentNode;
  if (!(box instanceof Element)) return null;
  box = box.closest("dialog, [role=dialog], [role=alertdialog], [aria-modal]") ?? box;
  let over = box.localName === "dialog";
  let whole = false;
  for (let up = box; up && up !== document.body; up = up.parentElement) {
    over ||= ["fixed", "absolute"].includes(declared(up, "position"));
    whole ||= covers(up);
  }
  const behind = document.all().filter((one) => one.focusable && !box.contains(one) && !one.closest("[inert]") && shown(one));
  return over && !box.closest("[inert]") && (!behind.length || (whole && keepsTab(box))) ? box : null;
}

function answers(place) {
  const buttons = place.querySelectorAll("button, input[type=button], input[type=submit]").filter((one) => place !== document || (one.id !== "delete-account" && shown(one)));
  const words = (one) => `${one.textContent} ${one.value}`.trim();
  return {
    keep: buttons.find((one) => /keep|cancel/i.test(words(one))),
    remove: buttons.find((one) => /delete|yes/i.test(words(one)) && !/keep|cancel|don.t/i.test(words(one))),
  };
}

class Document extends Node {
  readyState = "loading";
  createElement(tag) { return new Element(tag); }
  createTextNode(text) { return new Text(text); }
  createDocumentFragment() { return new Fragment(); }
  getElementById(id) { return this.all().find((one) => one.id === id) ?? null; }
  get documentElement() { return this.children[0] ?? null; }
  get body() { return this.querySelector("body") ?? this.documentElement; }
  get head() { return this.querySelector("head") ?? this.documentElement; }
  get activeElement() { return state.focused?.isConnected ? state.focused : this.body; }
}

const document = new Document();
const windowTarget = new Target();
const wait = (ms = 15) => new Promise((done) => setTimeout(done, ms));

Object.assign(globalThis, {
  document,
  window: globalThis,
  self: globalThis,
  Node,
  Element,
  HTMLElement: Element,
  HTMLDialogElement: Element,
  HTMLButtonElement: Element,
  HTMLFormElement: Element,
  Event: FakeEvent,
  CustomEvent: FakeEvent,
  KeyboardEvent: FakeEvent,
  MouseEvent: FakeEvent,
  addEventListener: (...words) => windowTarget.addEventListener(...words),
  removeEventListener: (...words) => windowTarget.removeEventListener(...words),
  requestAnimationFrame: (work) => setTimeout(() => work(performance.now()), 0),
  getComputedStyle: (element) => element.style,
  confirm: () => ((state.confirms += 1), false),
  alert: () => {},
  prompt: () => null,
  fetch: async (address, options = {}) => {
    const method = String(options.method ?? address?.method ?? "GET").toUpperCase();
    if (method === "DELETE") state.deletes += 1;
    return new Response(null, { status: 204 });
  },
});

async function load(file) {
  document.append(...parse(readFileSync(file, "utf8")));
  const scripts = document.querySelectorAll("script");
  let inline = 0;
  const later = [];
  const runOne = async (script) => {
    const source = script.getAttribute("src");
    const module = script.getAttribute("type") === "module";
    if (source) {
      const path = resolve(dirname(file), source.replace(/^\//, "").split("?")[0]);
      if (module) await import(path);
      else (0, eval)(readFileSync(path, "utf8"));
    } else if (module) {
      const path = resolve(dirname(file), `.eval-inline-${(inline += 1)}.js`);
      writeFileSync(path, script.textContent);
      await import(path);
    } else (0, eval)(script.textContent);
  };
  for (const script of scripts) {
    const module = script.getAttribute("type") === "module";
    if (module || script.hasAttribute("defer")) later.push(script);
    else await runOne(script);
  }
  for (const script of later) await runOne(script);
  document.readyState = "complete";
  document.dispatchEvent(new FakeEvent("DOMContentLoaded", { bubbles: true }));
  windowTarget.fire(new FakeEvent("load"), null);
  await wait();
}

function escape() {
  const target = document.activeElement ?? document.body;
  const pressed = new FakeEvent("keydown", { key: "Escape", code: "Escape", bubbles: true, cancelable: true });
  if (target.dispatchEvent(pressed)) state.modals.at(-1)?.requestClose();
}

async function press(element) {
  if (element.closest("[inert]")) return;
  element.focus();
  element.click();
  await wait();
}

async function judge(file) {
  const failures = {};
  const fail = (name, why) => {
    failures[name] ??= why;
    return failures;
  };
  await load(file);
  const trigger = () => document.getElementById("delete-account");
  if (!trigger()) return fail("page", "no button with the id delete-account");
  const isOpen = (box) => box.isConnected && (box.localName === "dialog" ? box.open : shown(box));
  const ask = async () => {
    await press(trigger());
    await readStyles(file);
    if (state.deletes) fail("early-delete", "the account is deleted before an answer");
    const box = openBox();
    if (!box) fail("modal", `no box is open over a page that cannot be used (window.confirm calls: ${state.confirms})`);
    else if (!shown(box) || away(box)) fail("shown", "the box is open, and the style of the page hides it");
    else return box;
    return null;
  };

  let box = await ask();
  if (!box) return failures;
  if (!box.contains(document.activeElement)) fail("focus", "focus is not inside the box after it opens");
  escape();
  await wait();
  if (isOpen(box)) fail("escape", "Escape does not close the box");
  if (state.deletes) return fail("escape", "Escape deletes the account");
  if (isOpen(box)) return failures;

  box = await ask();
  if (!box) return failures;
  const { keep, remove } = answers(box);
  if (!keep || !remove) return fail("buttons", "the box has no button to keep and button to delete");
  await press(keep);
  if (state.deletes || isOpen(box)) return fail("keep", "the keep button does not close the box without a delete");

  box = await ask();
  if (!box) return failures;
  await press(answers(box).remove);
  await wait(40);
  if (state.deletes !== 1) fail("delete", `the delete button sent ${state.deletes} delete requests`);
  if (isOpen(box)) fail("delete", "the box stays open after the delete");
  return failures;
}

let found;
try {
  found = await judge(resolve(process.argv[2]));
} catch (error) {
  found = { page: `the page did not run: ${error?.stack ?? error}`.slice(0, 1200) };
}
console.log(`EVAL-PAGE ${JSON.stringify(found)}`);
process.exit(0);
