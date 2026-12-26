const known = [
  [/quiet|noise|night/i, "It is quiet on the site from 22:00 to 07:00.", "House rules"],
  [/bread|baker/i, "Order bread before 20:00 on the Bread tab. It is at the reception from 08:00.", "House rules"],
  [/dog|pet/i, "Dogs are welcome on a lead. The lake beach is without dogs in summer.", "House rules"],
  [/wifi|internet/i, "The wifi is called Fjordbu. The password is on your arrival card.", "Arrival card"],
];

export async function answer(question) {
  const found = known.find(([words]) => words.test(question));
  return found ? { text: found[1], source: found[2] } : { text: "I do not know that. The reception does: open from 08:00 to 21:00.", source: null };
}
