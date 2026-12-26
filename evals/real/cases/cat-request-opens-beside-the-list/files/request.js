const card = document.querySelector('#request');
const id = new URLSearchParams(location.search).get('r');
const request = (DATA.requests ?? []).find((r) => String(r.id) === id);

function part(tag, text, kind) {
  const el = document.createElement(tag);
  if (text) el.textContent = text;
  if (kind) el.className = kind;
  return el;
}

function fact(name, value) {
  const el = part('div');
  el.append(part('dt', name), part('dd', value));
  return el;
}

function action(name, words, kind) {
  const form = part('form');
  form.method = 'post';
  form.action = `/requests/${request.id}/${name}`;
  form.append(part('button', words, kind));
  return form;
}

if (!request) {
  card.append(part('p', DATA.state === 'ready' ? 'This request has its answer already.' : 'The request did not load. Open the page again in a minute.'));
} else {
  const head = part('div', '', 'card-head');
  head.append(part('h2', request.cat));
  const facts = part('dl', '', 'facts');
  facts.append(fact('Owner', request.owner), fact('Stay', `${request.from} to ${request.to}`), fact('Price', `€${request.price.toFixed(2)}`), fact('Note', request.note || 'None'));
  const actions = part('div', '', 'actions');
  actions.append(action('approve', 'Approve', 'button'), action('decline', 'Decline', 'button plain'));
  card.append(head, facts, actions);
}
