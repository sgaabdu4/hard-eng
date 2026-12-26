export function tour(dates) {
  return dates.map((d) => `<li>${d.day} ${d.town}</li>`).join("");
}
