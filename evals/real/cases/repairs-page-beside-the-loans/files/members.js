const card = document.querySelector('#members');
const head = document.createElement('div');
head.className = 'card-head';
head.innerHTML = '<h2>This year</h2><span></span>';
card.append(head);

if (DATA.state === 'loading') {
  card.setAttribute('aria-busy', 'true');
  card.insertAdjacentHTML('beforeend', '<div class="bone"></div>'.repeat(3));
} else if (DATA.state === 'failed') {
  card.insertAdjacentHTML('beforeend', '<div class="note"><p>The members did not load.</p><button class="button" onclick="location.reload()">Try again</button></div>');
} else if (!DATA.members.length) {
  head.lastChild.textContent = '0';
  card.insertAdjacentHTML('beforeend', '<p class="note">Nobody has joined yet.</p>');
} else {
  head.lastChild.textContent = DATA.members.length;
  const list = document.createElement('ul');
  list.className = 'rows';
  for (const member of DATA.members) {
    const row = document.createElement('li');
    row.className = 'row';
    const name = document.createElement('strong');
    name.textContent = member.name;
    const since = document.createElement('span');
    since.className = 'soft';
    since.textContent = `Since ${member.since}`;
    row.append(name, since);
    list.append(row);
  }
  card.append(list);
}
