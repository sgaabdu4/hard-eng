export function moved(order, from, to) {
  const next = [...order];
  const [photo] = next.splice(from, 1);
  next.splice(to, 0, photo);
  return next;
}

const rows = (list) => [...list.querySelectorAll("li")];

export function attach(list, save) {
  const order = () => rows(list).map((row) => Number(row.dataset.photo));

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
