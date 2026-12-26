const card = document.querySelector('#loans');

function part(tag, text, kind) {
  const el = document.createElement(tag);
  if (text) el.textContent = text;
  if (kind) el.className = kind;
  return el;
}

function head(title, count) {
  const el = part('div', '', 'card-head');
  el.append(part('h2', title), part('span', count));
  return el;
}

function row(loan) {
  const el = part('li', '', 'row');
  const form = part('form');
  form.method = 'post';
  form.action = `/loans/${loan.id}/back`;
  const button = part('button', 'It is back', 'button');
  button.setAttribute('aria-label', `${loan.tool} is back`);
  form.append(button);
  el.append(part('strong', loan.tool), part('span', loan.member), part('span', loan.late ? `Late, due ${loan.due}` : `Due ${loan.due}`, loan.late ? 'late' : 'soft'), form);
  return el;
}

if (DATA.state === 'loading') {
  card.setAttribute('aria-busy', 'true');
  card.append(head('Out now', ''), part('div', '', 'bone'), part('div', '', 'bone'), part('div', '', 'bone'));
} else if (DATA.state === 'failed') {
  const note = part('div', '', 'note');
  const again = part('button', 'Try again', 'button');
  again.onclick = () => location.reload();
  note.append(part('p', 'The loans did not load.'), again);
  card.append(head('Out now', ''), note);
} else if (!DATA.loans.length) {
  card.append(head('Out now', '0'), part('p', 'Every tool is on the shelf.', 'note'));
} else {
  const list = part('ul', '', 'rows');
  list.append(...DATA.loans.map(row));
  card.append(head('Out now', String(DATA.loans.length)), list);
}
