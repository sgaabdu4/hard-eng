# Settings

`hard-eng.json` in the top folder. It is optional, but it needs `schema_version` when it is there.

A wrong entry is named with what it takes. This example holds every setting but `dart`:

```json
{
  "schema_version": 1,
  "base_branch": "develop",
  "environments": ["local", "staging", "production"],
  "screens": {
    "pages": ["apps/web/app"],
    "library": ["packages/ui/src"],
    "apps": [{ "app": "apps/web", "words": ["--start", "bun run start"] }]
  },
  "prepare": ["bun run generate"],
  "prepare_variables": ["API_URL"],
  "verify_minutes": 60,
  "flutter": "3.47.9",
  "xcode_settings": ["CODE_SIGNING_ALLOWED=NO"],
  "packages": ["web", "app"],
  "ci_seconds": 900,
  "revoked_keys": ["0123456789abcdef"],
  "settings_owners": ["apps/web/src/settings.ts", "packages/config/"],
  "delivery": [{ "name": "site", "command": ["bun", "run", "live-commit"], "branch": "main" }],
  "deploy_units": [{ "name": "site", "path": "apps/web" }],
  "functions": [{ "folder": "functions/feed", "events": ["databases.main.tables.posts.rows.*.update"], "writes": ["databases.main.tables.log"] }]
}
```

- `deploy_units`: `hard-eng units` and `hard-eng impact` need it.
- `environments`: each has its settings that are not secret in `environments/<name>.json`.
- `prepare`: runs on the hosted machine after the packages are installed. `prepare_variables` are repository variables of the host that it gets, never secrets.
- `verify_minutes`: the time limit of the hosted job `verify`, 30 to 360 minutes; 30 without it. Install writes it into the workflow.
- `packages`: folders with their own `package.json` and `bun.lock`, in a project with no `workspaces` and with a `package.json` at its root. A folder is named in letters, digits, spaces and `- _ . @ +`, because the name goes into the hosted jobs as it is. Each is judged and tested by itself, with its own `tsconfig.json`, `bunfig.toml` and installed packages; the root `tsconfig.json` should exclude them. `hard-eng install` writes an install of each into the hosted jobs, so run it again after you change the list.
- `flutter` or `dart`: the one SDK version of the hosted machine.
- `ci_seconds`: `hard-eng decide` refuses a merge when the job check or verify of CI ran longer. The limit of the base counts, or of a request whose only change is this number.
- `revoked_keys`: the keys of the Git history that you revoked, each by the fingerprint that `hard-eng whole` prints, never the key. `whole` does not name them again; a key in a file is still named.
- `settings_owners`: the settings files, and folders that end in `/`, that alone read environment variables. `check` names an added read elsewhere; tests, generated files and `*.config.*` files may read. The list of the base counts, so a change to it works from the next one.
- `delivery`: a command that prints `{"status": "passed", "revision": "<full ID of the live commit>"}`, for `hard-eng delivered`.
- `functions`: what no check can read of a backend function, so that one that starts itself is found. `events` when its settings are in another repository, `writes` when the ids of its tables come from outside the code; with more than one table there, a write that shows none is named and not judged.
- `screens.apps`: `"none": "<why>"` in place of `words` for an app with no screen check. While its pages are measured, the browser calls only this machine; `"--open", "api.example.com"` in `words` lets the pages call that host too. The server of the app itself is not held back, so give it test settings.
