"""Read the data used by the reference hooks from the pinned source tree."""

import importlib
import json
from pathlib import Path
import re

TABLES = {
    'comments': 'DRAG_MARKS',
    'ui_raw': '''STYLE_SUFFIXES SCRIPT_SUFFIXES HEX_VALUE COLOUR_FUNCTION COLOUR_NAME_ANY
        NOT_A_WORD QUOTED_TEXT COLOUR_PROPERTY LENGTH_PROPERTY LENGTH BARE_NUMBER DECLARATION
        CAMEL ATTRIBUTE_COLOUR QUOTED_HEX NOT_A_COLOUR DIGIT STYLE_OPEN APPLY ARBITRARY_COLOUR
        ARBITRARY_LENGTH PALETTE_CLASS BRACKET_GROUP STYLE_ATTRIBUTE IDENTIFIER''',
    'ui_rules': 'THEME_WORDS TRANSITION_CLASS TRANSITION_STYLE TAILWIND_COLOUR DART_COLOUR SWIFT_COLOUR',
    'ui_library': 'BASE_ELEMENTS BASE_ELEMENT',
    'ui_whole': 'DART_RAW SWIFT_RAW SYSTEM_COLOURS BARE_UTILITY CLASS_WORD SIZED SCALE',
    'ui_atomic': 'LAYERS ROOT_TAG DART_SCREEN_STYLE SWIFT_SCREEN_STYLE TW_UTILITY DETAILS_TAG EXPANDED STYLE_PROP',
    'ui_drag': 'WEB_LIBRARIES FLUTTER_PACKAGES WEB_FIELD FLUTTER_FIELD',
    'ui_loading': 'LOADING_TEXT BUSY_WORD LOADING_WORD DART_LOADING WEB_FRAME DART_FRAME',
    'pbt_guards': '''CONFIG_WEAK HASH_COMMENT_LINE QUINT_CLI_OFF QUINT_CMD_WORD JS_FC_DIRECT_NAMES
        JS_FC_WEAK RS_WITH_CASES RS_STRUCT_WEAK RS_KANI_UNWIND RS_KANI_ASSUME_FALSE DART_WEAK
        PY_MAX_EXAMPLES PY_STATEFUL_STEPS PY_PHASE_EXCLUDE''',
    'ai_retries': 'PY_CLIENT_MODULES PY_RETRY_MODULES JS_CLIENT_CLASSES JS_CLIENT_MODULES JS_RETRY_MODULES',
    'ci_cache': 'BROWSER_CACHE',
    'ci_secret_upload': 'BROWSER_OUTPUT AFTER_FAILURE SECRET_READ ALL_SECRETS',
    'real_clock': 'PYTHON_UI_HINTS DART_UI_HINTS UI_LIBRARY SELECTOR_CALL_HINTS PLAYWRIGHT_WAITS',
    'silent_drops': 'PY_HTTP_VERBS PY_HTTP_CLIENT PY_FAILED_STATUS',
    'e2e_writes': 'UI_STEP',
    'rust_switch_offs': 'RUST_CFG_ATTR',
    'python_dead_code_ast': 'DYNAMIC_ATTR_CALLS',
}


def data(value):
    if isinstance(value, re.Pattern):
        return {'pattern': value.pattern, 'flags': value.flags}
    if isinstance(value, (set, frozenset)):
        return sorted(value)
    if isinstance(value, dict):
        return {str(k): data(v) for k, v in value.items()}
    if isinstance(value, tuple):
        return [data(v) for v in value]
    return value


def reference_tables():
    result = {}
    for module, keys in TABLES.items():
        hook = importlib.import_module(module)
        for key in keys.split():
            result[module + '.' + key] = data(getattr(hook, key))
    sample = importlib.import_module('ui_raw').used_style_objects([(1, 'style={VARIABLE}')])
    result['ui_raw.USED_STYLE_OBJECT'] = data(sample)
    return result


def check_tables():
    path = Path(__file__).resolve().parents[1] / 'src/rules/hook_tables.json'
    if json.loads(path.read_text()) != reference_tables():
        raise ValueError('hook tables differ from the pinned source')
