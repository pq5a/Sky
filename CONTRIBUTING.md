# Working on Sky together

`main` should always build. Nobody commits to it directly: every change goes through a branch and a
pull request, so two people (and their Claudes) can work at the same time.

## First time

1. Accept the GitHub invitation to the repository.
2. Install the tools listed in the [README](README.md#building-it), plus the
   [GitHub CLI](https://cli.github.com), then run `gh auth login`.
3. Get the code and build it once:

   ```powershell
   gh repo clone pq5a/Sky
   cd Sky
   powershell -ExecutionPolicy Bypass -File build.ps1
   ```

4. Run `claude` in that folder. It reads `CLAUDE.md`, which has the rules below in more detail.

## Every change

1. Start a branch from the latest `main`.
2. Open a **draft pull request** early. It tells the other person what you're working on.
3. Keep it small, and merge it soon. Long-lived branches are what cause conflicts.
4. When the checks pass, mark it ready and merge it.
