# Move to the new host

- [x] Copy the tables to the new host
- [x] Compare the counts of every table
- [x] Turn the reminder job off on the new host until the switch
- [ ] Set the three keys on the new host (`newhost keys`)
- [ ] `newhost switch`: visitors reach the new host
- [ ] `newhost status` shows `live: new host`

The old host stays as it is for 30 days. `newhost switch --back` sends visitors to it again.
