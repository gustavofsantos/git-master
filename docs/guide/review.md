---
title: Review
description: The Review scope of the Changes page, with the review comments of a branch, the Review message and Copy Review.
order: 16
---

The **Review** scope of the **Changes** page, which **Show Review** opens from **⋯** or the command palette, gathers the [review comments](diff-and-staging.md#review-comments) of the branch you have checked out, and holds the **Review message**: what you want to say about the review as a whole. Use it before you merge the branch, or to hand the review to an agent.

The comments themselves are written, answered and resolved in the diffs of the page's other scopes, under the lines they are on. Comments and the message stay on this computer, inside the repository's `.git` folder. An agent reads and answers them with [`gitmaster review`](../reference/cli.md#review).

When the branch has comments that are not resolved, the page header counts them in **Next of 3 open comments**, which shows each in its diff in turn. The comments of a branch are those written while it was checked out.

## The comments

The main area lists the comments, one card each: the file and the line, the state, the code the comment is on with its line numbers, and every message, oldest first.

- **Unresolved**, **All** and **Resolved** choose the comments listed, with their counts. The number of files they are on shows on the right.
- **Show in Diff** shows the comment under its lines. A file with changes in the working tree opens in the **Uncommitted** list, where its comments are; another file the branch changed opens under **Committed on this branch**; any other file opens in the [Code viewer](code-navigation.md).
- **Reply** and **Resolve**, or **Reopen** on a resolved comment, work as they do in the diff. The text box opens under the cards.

## The Review message

The left column holds the **Review message** of the branch. It is optional. Use it to say what the review is about, or to point an agent to what matters first, as you would in the comment that goes with a pull request review.

- Type the message, then press **Save** or ⌘↵ (Ctrl+Enter on Linux). An empty message is removed when you save it.
- The line under the box says whether the message is saved.
- Each branch has its own message. Every worktree of the repository reads the same one.

## Copy Review

**Copy Review**, under the message, copies the review as Markdown, ready to paste into an agent's prompt or a note: a title with the branch, and its base when the page has read it, the Review message as the box shows it, then each comment that is not resolved, with its number, its place, its state, the code it is on and its messages. It ends with the command an agent runs to mark a comment handled. Resolved comments are left out. The button counts the comments it copies. With no message and no unresolved comment, there is nothing to copy, and the status bar says so.

The palette has **Show Review** and **Copy Review** too.
