# Security

Read this when a change touches sign-in, permissions, keys, payments, uploads, personal data, or text that a model reads.

For each thing worth protecting, follow the way from the caller to the data and find the one place on the server that says no. A hidden button protects nothing.

- **Who.** Can the caller choose the user, role or tenant in the request? What happens to the sessions after a password change, a role change, a sign-out and an expiry?
- **What.** Is each row, field, list, export and file checked for this person, also through the second way in: an API, a job, a webhook, an old route?
- **Input.** Follow text, links, paths and files to the place that runs, stores or fetches them. A path from input stays inside its folder after it is resolved. A fetched address cannot be an inner one.
- **Secrets.** Not in code, logs, the browser bundle or an error message. A leaked key is replaced first. Removing it from the history comes after.
- **Personal data.** Name each copy: table, log, analytics, backup, mail. Each has an owner, an end date and a way to delete it.
- **Money and messages.** The server sets the price. A repeated webhook or a second click counts one time. A limit on requests counts the signed-in person and leaves room for the reads of a page. An unattended job has a limit that also holds when every run fails. Test data never reaches a real person.
- **Models.** Text from outside can give orders to a model. The rights and the values of an action are checked in code, after the model answered.
- **Packages.** Judge the version in the lock file.

Prove both sides with tests at the server: the wrong person is refused, and the right one still gets through. For a database with row rules, test each role against each table.

A finding names who can do it, how, and what they get. Do not try it on a live system. Do not write an open gap into a public place.
