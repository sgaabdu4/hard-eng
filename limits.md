# Result store limits

- The test key does not hash every file in registry packages installed at the root or in a workspace. Editing those installed bytes directly or through another hard link can leave a pass reusable if the file is absent from the coverage report. The store checks declared dependency sources and resolves symbolic links. A hard link has no target path to resolve.
- A writer with access to the store can forge both an entry and its manifest. Digests detect damage but provide no proof of who wrote them.
- A test or build macro can read data outside the repository without listing it as a coverage source. Those reads, Git metadata, the network, the clock and randomness remain outside the key. A reported source outside the named files prevents storage.
- Case-insensitive filesystems are unverified. The Linux probes use distinct path names and do not exercise names that resolve to the same file when case is ignored.
- Host locale changes are unverified. The probes ran under one locale and the key has no separate host locale field.
