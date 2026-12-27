# Cuzdone: guide for AI assistants

Cuzdone is a monthly expense table on this computer. The user gives you a bank screenshot, a statement, an Excel/CSV
file or plain text and asks you to put it into Cuzdone. You turn it into rows and add them with the `cuzdone` command.
Talk to the user in the language they write in, briefly.

## Steps

1. Read everything the user gave and make one row per expense.
2. Check the rows. This writes nothing:

   ```
   cuzdone -add -try <<'EOF'
   2027-01-08 | Groceries | Migros | 1299.90
   2027-01-12 | Home | Sofa | 3500 | 1/9
   EOF
   ```

3. Fix the rows it reports. Leave out the ones marked as already there, unless the user says they are separate expenses.
   If the statement shows a total, compare it with the total of the check and explain any difference.
4. Show the user the final list as a table, with what you left out and why. Ask whether to add it, and to which wallet if
   there is more than one and the user did not say.
5. Only after the user says yes, run the same command without `-try`. Either every row is added or none.
6. Say how many were added and their total. If the user wants it back: `cuzdone -undo -yes` removes the last addition.

{RULES}
## Rules

- Keep the quotes in `<<'EOF'`, so that the shell does not run anything written in a row.
- Never edit data.json or added.json yourself. Use only the commands.
- The user does not have to close the app. New rows appear in the open window by themselves.

## Other commands

- `-w NAME` at the end uses another wallet for that command: `cuzdone -add -try -w Baby <<'EOF'`
- `cuzdone -l -m 1 -y 2027` lists the expenses of a month, `cuzdone -s -m 1 -y 2027` sums them up.
- `cuzdone -edit 3 "Groceries | Milk | 5" -m 1 -y 2027` and `cuzdone -rm 3 -yes -m 1 -y 2027` change and remove number 3 of
  that list. Only rows with a `*` can be changed this way.
- `cuzdone -help` shows everything.

## If you cannot run commands

Give the user one command to paste into a terminal, every row in single quotes. Take any `'` out of the rows.

`cuzdone -add '2027-01-08 | Groceries | Migros | 1299.90' '2027-01-12 | Home | Sofa | 3500 | 1/9'`

## This user, now

