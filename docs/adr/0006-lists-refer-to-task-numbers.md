# 6. Lists refer to task numbers and expire

Status: accepted (2026-12)

## Context

Before a meeting people want to gather the tasks they plan to bring up.
Subtasks, extra tags on each task or a second file would each add something
that has to be looked after, and Focus deliberately has none of them.

## Decision

A list is one line in its own section `## Lists` of the task file
(ADR 0001): a one-word name, the last day it is kept, and task numbers,
for example `- standup · until 2026-12-15 · 3, 7, 12`. The tasks themselves
don't change. The day after its date a list is deleted while loading.
Numbers whose task is gone for good leave the list before numbers are
given out again, so a list never points at a different task.

## Consequences

- Lists cost nothing once the meeting is over; nobody has to tidy them up.
- The tasks show no sign of being on a list; only `focus list` shows lists.
- A list is not for long-term grouping. Topics are for that.
