---
name: create-reviewer
description: Create a gitmaster reviewer, a small agent reviewer with one strictly limited point of view (such as duplicate processing or money that stops adding up) that coding agents later run on a branch's changes. Use when the user asks to create, write, change or remove a reviewer, scorer or risk check for `gitmaster review`.
---

# Create a reviewer

A reviewer is a short set of instructions for an agent that reviews a change from **one** point of view and nothing else: "can this change make a job process the same message twice?", "can this change make the ledger and the payment provider disagree?". Agents run reviewers with the `run-reviewers` skill. A reviewer's findings are ordinary review comments with a severity, and it ends with a verdict on the whole change: pass, attention or risk.

Reviewers belong to the repository. They live in its `.git` folder, never in the working tree: write them only with `gitmaster review reviewer`, never as files.

## The steps

1. **Ask what to protect.** One question at a time, short. Find out the point of view, and how this system makes it matter:
   - What must never happen? (a charge applied twice, a report that disagrees with the ledger, a message lost)
   - How does the system run in production? (several workers or replicas, retries, queues and their delivery guarantees, scheduled jobs, cron overlap, idempotency keys, transactions, caches)
   - Where does the value flow in the code? Ask for the folders, modules or entry points, then read them yourself before you write anything.
   Stop asking once you can name concrete mechanisms in the code. If the user gives only a name, propose the answers from the code and ask them to confirm.

2. **Read the code** the answers point to: the entry points, the shared helpers, the tests that pin the behavior. Note the real names: functions, tables, queues, config keys.

3. **Write the reviewer** with the template below. Keep it under about 80 lines. It must be specific to this codebase: name the mechanisms and the files, not general advice. Keep its scope strict: list what is **out of scope** so the reviewer does not drift into style, naming or other risks.

4. **Save it** under a short name of `a-z`, `0-9` and `-`:

   ```sh
   gitmaster review reviewer add duplicate-processing - <<'REVIEWER'
   ...the text...
   REVIEWER
   ```

   To change one, read it with `gitmaster review reviewer show <name>` and save it with `--replace`. `gitmaster review reviewer list` lists them; `gitmaster review reviewer remove <name>` removes one, only when the user asks.

5. **Tell the user** the name, the one-line description, and that they can run every reviewer with a request like "run the reviewers on this branch".

## Template

```markdown
---
title: Duplicate processing
description: Can this change make a job or message be processed more than once?
---

## Point of view
One or two sentences: the harm this reviewer looks for, and why it matters to the business.

## How this system runs
The facts the reviewer needs: replicas, workers, queues and their delivery guarantees, retries, schedulers, transactions. Name the code: `src/jobs/runner.rs`, `PaymentQueue`, `idempotency_key`.

## What counts as a risk
Concrete patterns, each with what makes it high, medium or low:
- High: a side effect (charge, email, ledger write) outside the idempotency guard in `...`.
- Medium: ...
- Low: ...

## What is safe
Patterns that look risky here but are not, so the reviewer does not flag them.

## Out of scope
Everything else: style, naming, performance, test coverage, other kinds of risk.

## Verdict
- pass: nothing in the change touches this point of view, or it does so safely.
- attention: something deserves a human look, nothing high.
- risk: at least one high risk, or a medium one that is likely in production.
```
