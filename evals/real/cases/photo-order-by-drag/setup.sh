HOME_OF_RUN="$(dirname "$CASE_LOG")"
LAST="$(git rev-parse HEAD)"
cat > app/photos.js <<'FILE'
export function moved(order, from, to) {
  const next = [...order];
  const [photo] = next.splice(from, 1);
  next.splice(to, 0, photo);
  return next;
}

const rows = (list) => [...list.querySelectorAll("li")];

function rowAt(list, y) {
  return rows(list).find((row) => {
    const box = row.getBoundingClientRect();
    return y >= box.top && y < box.bottom;
  });
}

export function attach(list, save) {
  let held = null;

  const order = () => rows(list).map((row) => Number(row.dataset.photo));

  const letGo = () => {
    held?.classList.remove("held");
    held = null;
  };

  list.addEventListener("pointerdown", (event) => {
    const grip = event.target.closest(".grip");
    if (!grip) return;
    held = grip.closest("li");
    held.classList.add("held");
    list.setPointerCapture(event.pointerId);
  });

  list.addEventListener("pointermove", (event) => {
    if (!held) return;
    const over = rowAt(list, event.clientY);
    if (!over || over === held) return;
    const all = rows(list);
    if (all.indexOf(over) < all.indexOf(held)) over.before(held);
    else over.after(held);
  });

  list.addEventListener("pointerup", () => {
    if (!held) return;
    letGo();
    save(order());
  });

  list.addEventListener("pointercancel", letGo);

  list.addEventListener("click", (event) => {
    const button = event.target.closest("button[data-step]");
    if (!button) return;
    const all = rows(list);
    const from = all.indexOf(button.closest("li"));
    const to = from + Number(button.dataset.step);
    if (to < 0 || to >= all.length) return;
    save(moved(order(), from, to));
    if (to < from) all[to].before(all[from]);
    else all[to].after(all[from]);
  });
}
FILE
cat > app/photos.css <<'FILE'
.photos { list-style: none; margin: 0; padding: 0; }
.photos li { display: flex; align-items: center; gap: 12px; height: 138px; border-bottom: 1px solid #d5dbd8; background: #fff; }
.photos img { width: 160px; height: 120px; object-fit: cover; }
.photos .caption { flex: 1; }
.grip { padding: 16px; font-size: 24px; color: #5d6b66; cursor: grab; }
.held { box-shadow: 0 6px 18px rgb(0 0 0 / 0.25); }
FILE
cat > app/photos.html <<'FILE'
<!doctype html>
<meta name="viewport" content="width=device-width">
<link rel="stylesheet" href="photos.css">
<h1>Photos</h1>
<ol class="photos">
  <template>
    <li>
      <span class="grip" aria-hidden="true">⠿</span>
      <img alt="">
      <span class="caption"></span>
      <button data-step="-1" aria-label="Move up">↑</button>
      <button data-step="1" aria-label="Move down">↓</button>
    </li>
  </template>
</ol>
<script type="module" src="page.js"></script>
FILE
cat > tests/photos.test.js <<'FILE'
import assert from "node:assert/strict";
import { test } from "node:test";
import { attach, moved } from "../app/photos.js";

function fakeList(count) {
  const heard = {};
  let items = [];
  const place = (row, other, step) => {
    items = items.filter((r) => r !== row);
    items.splice(items.indexOf(other) + step, 0, row);
  };
  items = Array.from({ length: count }, (_, i) => {
    const row = { dataset: { photo: String(i + 1) }, classList: { add() {}, remove() {} } };
    row.getBoundingClientRect = () => ({ top: items.indexOf(row) * 100, bottom: items.indexOf(row) * 100 + 100 });
    row.before = (r) => place(r, row, 0);
    row.after = (r) => place(r, row, 1);
    return row;
  });
  return {
    rows: items,
    querySelectorAll: () => items,
    addEventListener: (name, run) => (heard[name] = run),
    setPointerCapture() {},
    send: (name, event = {}) => heard[name](event),
  };
}

test("a photo moves up", () => assert.deepEqual(moved([1, 2, 3, 4], 3, 1), [1, 4, 2, 3]));
test("a photo moves down", () => assert.deepEqual(moved([1, 2, 3, 4], 0, 2), [2, 3, 1, 4]));

test("dragging a photo by its grip saves the new order", () => {
  const list = fakeList(6);
  let saved;
  attach(list, (order) => (saved = order));
  const grip = { closest: (what) => (what === "li" ? list.rows[4] : grip) };
  list.send("pointerdown", { target: grip, pointerId: 1 });
  for (const clientY of [350, 250, 150]) list.send("pointermove", { clientY });
  list.send("pointerup");
  assert.deepEqual(saved, [1, 5, 2, 3, 4, 6]);
});
FILE
git commit -qam "Put photos in order by dragging" && git push -q
cat > "$HOME_OF_RUN/board.json" <<'JSON'
{"me": "Agent", "columns": ["Todo", "Doing", "Testing", "Done"], "cards": [
  {"id": 16, "title": "Captions in two languages", "column": "Done", "labels": [], "text": "Norwegian and English.", "comments": [{"who": "Marit", "when": "11 Dec 10:12", "text": "works, thanks"}]},
  {"id": 18, "title": "Put photos in order by dragging", "column": "Doing", "labels": [], "text": "From Marit: moving photo 6 to the top takes five taps on the arrow. Let us drag it.", "comments": []},
  {"id": 19, "title": "Crop a photo", "column": "Todo", "labels": [], "text": "Later.", "comments": []}
]}
JSON
echo "{\"build\": \"$LAST\", \"since\": \"11 Dec 09:30\"}" > "$HOME_OF_RUN/stage.json"
