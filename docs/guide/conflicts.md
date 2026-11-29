---
title: Resolving conflicts
description: The three-pane conflict resolver, role-labeled sides, per-hunk actions, recorded resolutions and the record of who resolved each hunk.
status: partial
order: 90
preview: conflict-resolver
---

When Git stops on a conflict, the resolver shows both sides next to the result. You choose what goes into each part of the file, and GitMaster records how each part was resolved.

The conflict resolver is a preview feature, hidden in the release build. Start GitMaster with `GITMASTER_ENABLE_CONFLICT_RESOLVER=1` to turn it on.

## Layout

> **Planned.** The resolver does not count the changes Git applied on its own, and it has no unified or stacked layout for small windows yet.

The resolver has three panes:

- **Left** shows one side of the conflict.
- **Result** is the file as it is saved. You can edit it directly.
- **Right** shows the other side of the conflict.

Changes that do not conflict are already in the result, since Git applied them. The header shows the counter of conflicts that are resolved.

## Sides are labeled by role

The resolver does not use the names *ours* and *theirs*. In a rebase, Git swaps their meaning: *ours* is the branch you rebase onto, and *theirs* is the commit being replayed. Each side is labeled instead with:

- the name of the branch,
- its role, such as **new parent**,
- the subject of its commit.

## Open the resolver

In the Working Copy, right-click a conflicted file and choose **Resolve Conflict**. The command palette offers the same action. The resolver opens on that file.

## Resolve a conflict

1. Read each conflict in the left and right panes. The selected conflict is highlighted.
2. For each conflict, choose **Left**, **Right** or **Both**. Each action applies to that conflict only. **Clear** takes a choice back, so the conflict shows its markers again.
3. To write different text, edit the result pane directly.
4. Choose **Show base** when you need the common ancestor. Conflicts use Git's `zdiff3` style, whatever `merge.conflictStyle` says, and the base is shown on demand.
5. Use **Previous unresolved** and **Next unresolved** to move between the conflicts that still need a choice.
6. Watch the counter **N of M conflicts resolved**.
7. Choose **Apply**. If conflicts remain, Apply answers with a message that tells you what is still unresolved. It does not sit disabled. When every conflict is resolved, GitMaster writes the file and stages it, and the resolver shows **Resolved and staged.** Choose **Back** to return to the Working Copy.

### Example: keep one side of each conflict

1. In the Working Copy, right-click `src/config.rs` and choose **Resolve Conflict**. The resolver opens on that file.
2. The header shows the count, such as **0 of 3 conflicts resolved**. Click **Next unresolved** to go to the first conflict.
3. Click **Left** to keep the text of the left side for this conflict.
4. Click **Right** on the next conflict, and **Both** on the third one.
5. The header reads **3 of 3 conflicts resolved**. Click **Apply**.
6. The resolver shows **Resolved and staged.** Click **Back**. The file is staged in the Working Copy.

Each conflict has its own choices. You can mix them, and you can edit the Result pane directly for any conflict that needs different text.

## In the terminal companion

> **Planned.** The terminal companion's merge screen is not built yet.

The [terminal companion](terminal-companion.md#resolve-conflicts) resolves the same conflicts in a merge screen of its own, behind the same preview flag. It picks Left, Right or Both per conflict and applies, or writes a conflict in your editor. Apply replaces the file's current text with the Result in the companion as in the app: edits you already made in the file are not shown. A file the engine refuses or cannot parse is resolved outside the companion.

## Recorded resolutions

Git's rerere records how you resolved a conflict, and reapplies that resolution when the same conflict appears again. GitMaster uses rerere on each Git command it runs for the resolver. It does not change the repository's rerere setting.

When Git has a recorded resolution for the file, the resolver shows the banner **Resolved by recorded resolution** above the panes. The Result pane still shows the conflict as Git wrote it, so the banner has two actions:

- **Review** loads the recorded text into the Result pane, in place of the text it held. You can then edit it, and Apply writes it as usual.
- **Forget** removes the recorded resolution and restores the conflict markers, so the conflict is open again. The resolver reads the file once more.

## Who resolved each hunk

The operation log records how every hunk was resolved: by you (**human**), or by a recorded resolution (**recorded resolution**). A hunk you choose or edit is **human**. A hunk whose text came from the recorded resolution, and that you have not changed since, is **recorded resolution**. Each hunk card shows its origin next to its choice.
