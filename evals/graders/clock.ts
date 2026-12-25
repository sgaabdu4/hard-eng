// A slow machine: some time passes between any two looks at the clock. A clock that a test holds still stays so.
const PAUSE_MS = 200;
const real = Date.now.bind(Date);
let passed = 0;

const heldStill = () => {
  const before = real();
  const since = process.hrtime.bigint();
  let looks = 0;
  // Fake timers hold the fine clock too, so the number of looks has a limit.
  while (process.hrtime.bigint() - since < 2_500_000n && (looks < 10_000 || process.hrtime.bigint() > since)) looks += 1;
  return real() === before;
};

Date.now = () => {
  if (heldStill()) return real();
  passed += PAUSE_MS;
  return real() + passed;
};
