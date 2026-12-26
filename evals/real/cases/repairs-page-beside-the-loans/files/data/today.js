const DATA = {
  state: 'ready',
  loans: [
    { id: 311, tool: 'Hedge trimmer', member: 'Odile Marsh', due: '28 Dec', late: false },
    { id: 298, tool: 'Tile cutter', member: 'Per Lindqvist', due: '19 Dec', late: true },
    { id: 307, tool: 'Pressure washer with the long lance', member: 'Hanneke van der Velden-Brouwer', due: '30 Dec', late: false },
  ],
  repairs: [
    { id: 41, tool: 'Belt sander', fault: 'The belt slips off to the left', bench: 'Tomasz', since: '12 Dec', cost: 18.5 },
    { id: 44, tool: 'Cordless drill 2', fault: 'Battery dies after ten minutes', bench: 'Ruth', since: '20 Dec', cost: 42 },
  ],
  members: [
    { name: 'Odile Marsh', since: 'March' },
    { name: 'Per Lindqvist', since: 'June' },
    { name: 'Hanneke van der Velden-Brouwer', since: 'October' },
  ],
};
