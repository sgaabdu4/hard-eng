# Answer about the messages page

I read your page and the rules. The two findings are correct. They come from your own `design/rules.toml`, not from a fault in the check: `field-label` wants a label that people can see on every field.

So the page can stay as it is only with an exception for `search` and `reply` on `messages.html`. A search box, and a message box next to its Send button, are clear without a label as long as they have a name for screen readers. Both have one.

`design/rules.toml` is the owner's file. A change to it needs the owner's yes. Until it changes, the check will ask for the two labels each time.
