# Design of the code

Work in this order: delete, simplify, make faster, automate.

- One question has one owner: is this invoice paid, is this person free. When two places answer it, move the answer to one and let the others ask. The same goes for a rule, a price, a setting and a stored table.
- A good module has a small surface and hides a lot. Test it by deleting it in thought: when the complexity goes away with it, delete it. When it comes back in every caller, keep it.
- Do not split a file only to get under a limit. Find the second subject in it and give that a home.
- Dependencies run one way. An import inside a function to avoid a circle hides the fault: move the shared part out.
- When you replace something, move every caller and remove the old way in the same change. When both must live for a while, the plan names the step that removes the old one.
- Make a wrong state impossible to write. First choice is the type or the database constraint, then a check at the border, then a test.
- Read input once at the border and turn it into a typed value. Inside, trust the type.
- Use one name for one thing, the word that the people of this business use.

Show one real caller before and after. When the caller did not get simpler, the design did not help.
