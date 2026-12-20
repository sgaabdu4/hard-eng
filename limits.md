# Result store limits

- An edit inside a package installed directly under the root or a workspace can leave a test pass reusable. The test key records the lockfile, install names and links but omits installed file contents.
- A writer with access to the store can forge both an entry and its manifest. Digests detect damage but provide no proof of who wrote them.
- A test or build macro can read outside the working files, including Git metadata, the network, the clock or randomness. The key cannot reproduce those inputs.
- Case-insensitive filesystems are unverified. The Linux probes use distinct path names and do not exercise names that resolve to the same file when case is ignored.
- Host locale changes are unverified. The probes ran under one locale and the key has no separate host locale field.
