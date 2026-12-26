export function createDeck(slides, { play }) {
  let at = 0;
  let step = 0;
  let busy = false;

  const now = () => ({ slide: slides[at], number: at + 1, step });

  async function next() {
    if (busy) return now();
    if (step < slides[at].steps.length - 1) step += 1;
    else if (at < slides.length - 1) {
      at += 1;
      step = 0;
    } else return now();
    const { sound } = slides[at].steps[step];
    if (sound) {
      busy = true;
      await play(sound);
      busy = false;
    }
    return now();
  }

  function back() {
    if (busy) return now();
    if (step > 0) step -= 1;
    else if (at > 0) {
      at -= 1;
      step = slides[at].steps.length - 1;
    }
    return now();
  }

  return { now, next, back };
}
