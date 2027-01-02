# Working in this repo

- Never commit to `main`. Changes reach it only by merging a pull request.
- For every change:
  1. Update `main`.
  2. Make a new branch from it with a short name.
  3. Commit there.
  4. Push the branch and open a pull request.
  5. Have a separate subagent review the pull request.
  6. Fix what the review finds, and have the fixes reviewed too.
  7. When the review finds nothing left to fix, merge the pull request.
- A pull request is merged only when its `tests` check is green. A failing test is fixed, never skipped or deleted to get it green.
- By default I don't review, approve or merge by hand, so don't wait for me unless I say so.
- Exception: `full` (the full edition) and `gh-pages` (the website) are updated directly, without a pull request.
