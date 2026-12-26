const card = document.querySelector('#requests');

function part(tag, text, kind) {
  const el = document.createElement(tag);
  if (text) el.textContent = text;
  if (kind) el.className = kind;
  return el;
}

function head(count) {
  const el = part('div', '', 'card-head');
  el.append(part('h2', 'Waiting for an answer'), part('span', count));
  return el;
}

function row(request) {
  const el = part('li');
  const link = part('a');
  link.href = `request.html?r=${request.id}`;
  link.append(part('strong', request.cat), part('span', `${request.owner}, ${request.from} to ${request.to}`));
  el.append(link);
  return el;
}

if (DATA.state === 'loading') {
  card.setAttribute('aria-busy', 'true');
  card.append(head(''), part('div', '', 'bone'), part('div', '', 'bone'), part('div', '', 'bone'));
} else if (DATA.state === 'failed') {
  card.append(head(''), part('p', 'The requests did not load. Open the page again in a minute.', 'note'));
} else if (!DATA.requests.length) {
  card.append(head('0'), part('p', 'Every request has an answer.', 'note'));
} else {
  const list = part('ul', '', 'rows');
  list.append(...DATA.requests.map(row));
  card.append(head(String(DATA.requests.length)), list);
}
