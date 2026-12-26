export function loans(data) {
  const rows = data ? data.loans.map((l) => `<tr><td>${l.tool}</td><td>${l.back}</td></tr>`).join("") : '<tr><td colspan="2">Loading your loans...</td></tr>';
  return `<h1>Your loans</h1><table><thead><tr><th>Tool</th><th>Bring back</th></tr></thead><tbody>${rows}</tbody></table>`;
}

export function tools(data) {
  const cards = data ? data.tools.map((t) => `<li><b>${t.name}</b> <span>${t.free ? "Free now" : "Lent out"}</span></li>`).join("") : "<li>Loading the tools...</li>";
  return `<h1>Borrow a tool</h1><ul class="tools">${cards}</ul>`;
}

export function profile(data) {
  const body = data ? `<p>${data.member.name}</p><p>Member since ${data.member.since}</p><p>Card ${data.member.card}</p>` : "<p>Loading your profile...</p>";
  return `<h1>Your profile</h1>${body}`;
}
