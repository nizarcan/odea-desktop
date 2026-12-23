# Issue triage

[Copilot Triage](https://github.com/crmne/copilot-triage) assesses new and reopened issues, new discussions and pull requests, and maintainers handle uncertain decisions. Follow the reporting and closure policy in [CONTRIBUTING.md](../../CONTRIBUTING.md#before-opening-an-issue).

## What triage does

- It uses the report, the latest five comments and previous bot replies, adds up to two labels and may condense a long new issue into one concise recap.
- Follow-up replies must add help: a necessary question, a supported answer, an applicable policy, a released fix or a useful issue link.
- Clear duplicates can be closed after comparison; related reports stay open. Maintainers handle uncertain decisions and removing obsolete labels.
- It uses scoped read-only tools to investigate. Only conversation state and the CLI installation are cached. Model failures stay in the job summary.
- Bot comments are skipped; configured error-monitoring bots can open reports. A party-popper reaction marks a completed assessment, including one that needed no reply; it does not promise acceptance or a fix.

## Triggers and controls

- Human follow-ups can trigger reassessment. The agent decides whether a reply would help; repeated updates and thanks usually need none.
- Use `/triage` to request reassessment, `/triage mute` to stop automatic replies, or maintainer-only `/triage unmute` to resume them.
- Run **Issue assessment** from Actions with the report kind and number. Preview is enabled by default; turn it off to apply the result.

## Configuration

- The `COPILOT_ISSUE_ASSESSMENT_ENABLED` repository variable controls the workflow.
- Edit `.github/triage.yml` for labels, replies, source files, response policy and pull-request triage.
- The shared action follows tested `v0` releases in `.github/workflows/issue-assessment.yml`; its implementation and regression tests live in the Copilot Triage repository.
