---
title: Review
description: The Review page of a branch, with its changed files, its review comments, the Review message and Copy Review.
order: 25
---

The **Review** page in the sidebar is where you review the branch you have checked out, before you merge it or hand it to an agent. It shows the changes of the branch against its base, every [review comment](diff-and-staging.md#review-comments) written on the branch, and the **Review message**: what you want to say about the review as a whole.

Comments and the message stay on this computer, inside the repository's `.git` folder. An agent reads and answers them with [`gitmaster review`](../reference/cli.md#review).

## The header

The header names the branch and its base, such as **Review · feature/ledger-export → main**, then the number of changed files and the lines added and removed. **Copy Review** is on the right: it puts the review on the clipboard (see [Copy Review](#copy-review)). When some comments are not resolved, the button counts them.

The sidebar's **Review** entry shows how many comments of the branch are not resolved, when there are any.

## Changed Files

**Changed Files** lists the files the branch changed against its base, as the Changes page's [Branch tab](compare-changes.md) does, and shows their diff beside the list. Click a file to bring its diff into view.

- **Base** picks the branch the review is against. It is the same base as the Branch tab's: picking one on either page changes both.
- A file with comments that are not resolved shows their count after its line counts.
- The comments show in the diff under the lines they are on, and you write, reply, resolve and reopen there as in the Working Copy's diff. A file you changed again in the working tree shows its comments on the Changes page's Uncommitted tab instead, where its lines are.

## Review Notes

**Review Notes** lists the comments of the branch, one card each: the file and the line, the state, the code the comment is on with its line numbers, and every message, oldest first. The comments of the branch are those written while it was checked out.

- **Unresolved**, **All** and **Resolved** choose the comments listed, with their counts.
- **Show in Diff** opens the comment's file on **Changed Files**. A file the branch did not change opens in the [Code viewer](code-navigation.md).
- **Reply** and **Resolve**, or **Reopen** on a resolved comment, work as they do in the diff. The text box opens under the cards.

## The Review message

Beside the notes, the **Review message** box holds one message for the branch. It is optional. Use it to say what the review is about, or to point an agent to what matters first, as you would in the comment that goes with a pull request review.

- Type the message, then press **Save** or ⌘↵ (Ctrl+Enter on Linux). An empty message is removed when you save it.
- The line under the box says whether the message is saved.
- Each branch has its own message. Every worktree of the repository reads the same one.

## Copy Review

**Copy Review** copies the review as Markdown, ready to paste into an agent's prompt or a note: a title with the branch and its base, the Review message as the box shows it, then each comment that is not resolved, with its number, its place, its state, the code it is on and its messages. It ends with the command an agent runs to mark a comment handled. Resolved comments are left out. With no message and no unresolved comment, there is nothing to copy, and the status bar says so.

The palette has **Show Review** and **Copy Review** too.
