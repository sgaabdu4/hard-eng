import 'dart:convert';
import 'dart:io';
import 'dart:math';

final String _place = Platform.environment['HARD_ENG_COUNT'] ?? '';
final RandomAccessFile _log = File(
  '$_place/log/${pid}_${Random().nextInt(1 << 32)}.jsonl',
).openSync(mode: FileMode.append);
final Set<Object?> _asking = {
  ...(jsonDecode(File('$_place/project.json').readAsStringSync()) as Map)['asking'] as List,
};

/// So many calls from one place can be a loop.
const _many = 3;

/// A helper that no project code called in so many calls is a step of the test itself.
const _sure = 20;

int _count = 0;
int _unit = 0;
String _at = '';

/// The file of the test that runs.
String _test = '';

/// The file whose tests run now, when one program holds several.
String? _file;
Map<String, StackTrace> _firsts = {};
Map<int, int> _asked = {};
final Map<int, _Open> _open = {};

/// The calls that began and did not hand back their answer yet, outer ones first: the site and the number.
List<(int, int)> _begun = [];

/// Since the last step of a test, so that the order of the test files changes nothing.
final Map<String, int> _seen = {};

class _Open {
  _Open(this.method, int size) : args = List.filled(size, ''), open = size, unit = _unit, at = _at;

  final String method;
  final int unit;
  final String at;
  final List<String> args;
  int on = 0;

  /// So many arguments have no value yet.
  int open;

  void take(int number, String label, Object? value) {
    args[number] = '$label=${jsonEncode(value, toEncodable: _shown)}';
    open--;
  }
}

void _write(Object row) => _log.writeStringSync('${jsonEncode(row)}\n');

final _frame = RegExp(r'\(package:PACKAGE/([^:)]+):(\d+)');

/// The places of the package on the stack, from the call outwards.
List<String> _frames(StackTrace trace) => [
  for (final found in _frame.allMatches('$trace'))
    if (found[1] != 'HELPER') 'FOLDER${found[1]}:${found[2]}',
];

Object? _shown(Object? value) {
  final text = '$value';
  final isUnnamed = text.startsWith('Instance of') || text.contains('Closure');
  return isUnnamed ? '$text#${identityHashCode(value)}' : text;
}

void heFile(String file) => _file = file;

/// Notes each path that the tests look at, since they run in a copy and must see what the project holds.
base class _Paths extends IOOverrides {
  _Paths(this.test);

  final String test;
  final Set<String> _known = {};
  final RandomAccessFile _out = File(
    '$_place/read/${pid}_${Random().nextInt(1 << 32)}.jsonl',
  ).openSync(mode: FileMode.append);

  String _see(String path) {
    if (_known.add(path)) _out.writeStringSync('${jsonEncode([test, path])}\n');
    return path;
  }

  @override
  File createFile(String path) => super.createFile(_see(path));
  @override
  Directory createDirectory(String path) => super.createDirectory(_see(path));
  @override
  Link createLink(String path) => super.createLink(_see(path));
  @override
  void setCurrentDirectory(String path) => super.setCurrentDirectory(_see(path));
  @override
  Future<FileStat> stat(String path) => super.stat(_see(path));
  @override
  FileStat statSync(String path) => super.statSync(_see(path));
  @override
  Future<FileSystemEntityType> fseGetType(String path, bool followLinks) =>
      super.fseGetType(_see(path), followLinks);
  @override
  FileSystemEntityType fseGetTypeSync(String path, bool followLinks) =>
      super.fseGetTypeSync(_see(path), followLinks);
}

/// The first call of a test file.
void Function() heStart(String test) {
  IOOverrides.global = _Paths(test);
  return heTest;
}

/// Without a step of its own a test is no single request, so its calls are left out.
void heTest() {
  _begun = [];
  _next('!');
}

void heStep(String at) {
  _test = _file ?? at.substring(0, at.lastIndexOf(':'));
  _seen.clear();
  _begun = [];
  _next(at);
}

bool heIs(String at) {
  heStep(at);
  return true;
}

T heAfter<T>(bool isTest, String at, T value) {
  if (isTest) {
    _next(at);
  } else {
    heHelp(at);
  }
  return value;
}

void _next(String at) {
  _unit++;
  _at = at;
  _firsts = {};
  _asked = {};
}

void heHelp(String at) {
  final times = _seen[at] ?? 0;
  if (times < 0) return;
  if (times < _sure) {
    final isCalled = _frames(StackTrace.current).any((place) {
      return _asking.contains(place.substring(0, place.lastIndexOf(':')));
    });
    _seen[at] = isCalled ? -1 : times + 1;
    if (isCalled) return;
  }
  _next(at);
}

void _ask(int site, _Open call) {
  _count++;
  final outer = _begun.lastOrNull?.$2;
  _begun.add((site, _count));
  final now = StackTrace.current;
  final key = '${call.on} ${call.method} ${call.args.join(' ')}';
  final isSame = call.unit == _unit;
  final first = isSame ? _firsts[key] : null;
  if (isSame) _firsts.putIfAbsent(key, () => now);
  final times = _asked[site] = (_asked[site] ?? 0) + 1;
  _write({
    'n': _count,
    'e': call.unit,
    't': call.at,
    's': site,
    'a': call.args,
    'o': call.on,
    'p': ?outer,
    if (first != null || times == _many) ...{'w': _test, 'f': _frames(now)},
    if (first != null) 'g': _frames(first),
  });
}

/// With the values that change nothing when they are read once more.
int heCall(int site, String method, int size, Map<int, (String, Object?)> early) {
  final call = _open[site] = _Open(method, size);
  early.forEach((number, value) => call.take(number, value.$1, value.$2));
  return site;
}

int heChange(int site) {
  _begun.add((site, ++_count));
  _write({'n': _count, 'e': _unit, 't': _at, 's': site, 'a': const <String>[]});
  return site;
}

T heBegins<T>(int site, T receiver) {
  heChange(site);
  _begun.removeLast();
  return receiver;
}

T heOn<T>(int site, T receiver) {
  final call = _open[site];
  if (call == null) return receiver;
  call.on = identityHashCode(receiver);
  if (call.open == 0) {
    _open.remove(site);
    _ask(site, call);
  }
  return receiver;
}

T heValue<T>(int site, int number, String label, T value) {
  final call = _open[site];
  if (call == null) return value;
  call.take(number, label, value);
  if (call.open == 0) {
    _open.remove(site);
    _ask(site, call);
  }
  return value;
}

/// Beside the call, so that its type stays, and an operator, because it stands on the line where the call begins: a
/// name after the call would make its last line one that a test can cover.
extension HeGot<T> on (int, T) {
  T operator ~() => _got($1, $2) as T;
}

/// The answer, or a promise of it that also hands on the failure: a listener beside the first one would hide a failure
/// that nobody waits for.
Object? _got(int site, Object? value) {
  final place = _begun.lastIndexWhere((one) => one.$1 == site);
  if (place < 0) return value;
  final number = _begun[place].$2;
  _begun = _begun.sublist(0, place);
  void got([Object? result]) => _write({'k': number, 'v': _ids(result)});
  if (value is! Future) {
    got(value);
    return value;
  }
  // A future of a class of its own can do more, so it stays as it is, and nothing is known about its answer.
  if (!'${value.runtimeType}'.startsWith('Future<')) return value;
  value.then(got, onError: (_) => _write({'k': number, 'x': true}));
  return value.whenComplete(() {});
}

Object? _id(Object? row) {
  if (row is Map) return row[r'$id'] ?? row['id'];
  final one = row as dynamic;
  for (final read in [() => one.userId, () => one.id, () => one.$id]) {
    try {
      return read();
    } on Object {
      continue;
    }
  }
  return null;
}

List<String> _ids(Object? result) {
  final rows = switch (result) {
    final Map<Object?, Object?> map => map.keys,
    final Iterable<Object?> list => list,
    _ => const <Object?>[],
  };
  return [
    for (final row in rows)
      if (row is String) row else if (_id(row) case final String id) id,
  ];
}
