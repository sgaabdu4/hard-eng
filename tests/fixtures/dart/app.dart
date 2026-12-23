int add(int a, int b) => a + b;

int never(int a) {
  var total = 0;
  for (var i = 0; i < a; i++) {
    total += i;
  }
  return total;
}

String pick(bool x) {
  if (x) {
    return 'a';
  }
  return 'b';
}
