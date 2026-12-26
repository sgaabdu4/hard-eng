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
final Map<int, int> _lastOf = {};
final Map<int, _Open> _open = {};
final Map<String, int> _seen = {};

class _Open {
  _Open(this.method, this.size) : unit = _unit, at = _at;

  final String method;
  final int size;
  final int unit;
  final String at;
  final List<String> args = [];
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

void heStep(String at) {
  _test = _file ?? at.substring(0, at.lastIndexOf(':'));
  _next(at);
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
  _lastOf[site] = _count;
  final now = StackTrace.current;
  final key = '${call.method} ${call.args.join(' ')}';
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
    if (first != null || times == _many) ...{'w': _test, 'f': _frames(now)},
    if (first != null) 'g': _frames(first),
  });
}

int heCall(int site, String method, int size) {
  final call = _Open(method, size);
  if (size == 0) {
    _ask(site, call);
  } else {
    _open[site] = call;
  }
  return site;
}

T heValue<T>(int site, String label, T value) {
  final call = _open[site];
  if (call == null) return value;
  call.args.add('$label=${jsonEncode(value, toEncodable: _shown)}');
  if (call.args.length == call.size) {
    _open.remove(site);
    _ask(site, call);
  }
  return value;
}

extension HeGot<T> on (int, T) {
  T get heGot {
    final number = _lastOf[$1];
    final Object? value = $2;
    void got([Object? result]) => _write({'k': number, 'v': _ids(result)});
    if (value is Future) {
      value.then(got, onError: (_) {});
    } else {
      got(value);
    }
    return $2;
  }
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
