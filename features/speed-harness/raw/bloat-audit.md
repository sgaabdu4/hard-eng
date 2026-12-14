# bloat-audit.out

Raw output; ANSI color codes removed.

```text
{
  "files_scanned": 830,
  "limit": 25,
  "counts": {
    "test_only_modules": 0,
    "thin_wrapper_modules": 1,
    "pass_through_functions": 63
  },
  "test_only_modules": [],
  "thin_wrapper_modules": [
    {
      "path": ".hooks/shared_checkout.py",
      "code_lines": 32,
      "reexport_only": false,
      "importers": [
        ".hooks/agent_hooks.py"
      ]
    }
  ],
  "pass_through_functions": [
    {
      "path": ".hooks/browser_engine.py",
      "line": 201,
      "name": "resolve_native_browser",
      "callee": "_resolve_native",
      "review_candidate": true
    },
    {
      "path": ".hooks/challenge.py",
      "line": 190,
      "name": "agy_read_only_settings",
      "callee": "agy_settings",
      "review_candidate": true
    },
    {
      "path": ".hooks/challenge.py",
      "line": 760,
      "name": "unavailable",
      "callee": "outcome.startswith",
      "review_candidate": true
    },
    {
      "path": ".hooks/challenge_host.py",
      "line": 101,
      "name": "refusal",
      "callee": "ValueError",
      "review_candidate": true
    },
    {
      "path": ".hooks/ci_jobs.py",
      "line": 162,
      "name": "language_filter",
      "callee": "LanguageFilter",
      "review_candidate": true
    },
    {
      "path": ".hooks/command_words.py",
      "line": 105,
      "name": "refusal",
      "callee": "ValueError",
      "review_candidate": true
    },
    {
      "path": ".hooks/comments.py",
      "line": 409,
      "name": "switch_off_form",
      "callee": "SWITCH_OFF_FORMS.get",
      "review_candidate": true
    },
    {
      "path": ".hooks/debt.py",
      "line": 198,
      "name": "stable_rules",
      "callee": "RULE_FOLDER.sub",
      "review_candidate": true
    },
    {
      "path": ".hooks/debt_rules.py",
      "line": 38,
      "name": "rule_form",
      "callee": "neutral",
      "review_candidate": true
    },
    {
      "path": ".hooks/deno_setup.py",
      "line": 95,
      "name": "read_deno_config",
      "callee": "jsonc_config",
      "review_candidate": true
    },
    {
      "path": ".hooks/deno_setup.py",
      "line": 151,
      "name": "deno_workspace_matches",
      "callee": "_matches_workspace_rules",
      "review_candidate": true
    },
    {
      "path": ".hooks/dependency_graph.py",
      "line": 310,
      "name": "reachable",
      "callee": "_reachable_edges",
      "review_candidate": true
    },
    {
      "path": ".hooks/e2e_accounts_py.py",
      "line": 121,
      "name": "_fixture_teardown_spans",
      "callee": "_yield_after_spans",
      "review_candidate": true
    },
    {
      "path": ".hooks/e2e_workflow_scope.py",
      "line": 128,
      "name": "defaults_working_dir",
      "callee": "_defaults_run_str",
      "review_candidate": true
    },
    {
      "path": ".hooks/env_config_scan.py",
      "line": 423,
      "name": "hardcoded_value_hits",
      "callee": "format_hardcoded_hits",
      "review_candidate": true
    },
    {
      "path": ".hooks/fallow_report.py",
      "line": 208,
      "name": "subcommand",
      "callee": "next",
      "review_candidate": true
    },
    {
      "path": ".hooks/forge.py",
      "line": 234,
      "name": "project_api_path",
      "callee": "quote",
      "review_candidate": true
    },
    {
      "path": ".hooks/gate_cache.py",
      "line": 77,
      "name": "store",
      "callee": "gate_store",
      "review_candidate": true
    },
    {
      "path": ".hooks/gate_config.py",
      "line": 180,
      "name": "listed_names",
      "callee": "listed_with_blobs",
      "review_candidate": true
    },
    {
      "path": ".hooks/hot_paths.py",
      "line": 39,
      "name": "glob_literal",
      "callee": "GLOB_SPECIAL.sub",
      "review_candidate": true
    },
    {
      "path": ".hooks/local_edits.py",
      "line": 382,
      "name": "setup_may_write",
      "callee": "maybe_setup_written",
      "review_candidate": true
    },
    {
      "path": ".hooks/local_ui_proof.py",
      "line": 236,
      "name": "_opened_sets_problem",
      "callee": "measured_digest_problem",
      "review_candidate": true
    },
    {
      "path": ".hooks/lock_lines.py",
      "line": 21,
      "name": "_text",
      "callee": "SIZE.sub",
      "review_candidate": true
    },
    {
      "path": ".hooks/look.py",
      "line": 908,
      "name": "listed_images",
      "callee": "cast",
      "review_candidate": true
    },
    {
      "path": ".hooks/look_critique.py",
      "line": 50,
      "name": "problem",
      "callee": "ValueError",
      "review_candidate": true
    }
  ]
}
```
