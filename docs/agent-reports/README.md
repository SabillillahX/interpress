# Agent Reporting System

## Purpose

This directory structure provides a standardized location for specialist agents to submit factual investigation reports during the FluentRead migration audit (Milestone 0). It ensures:

- Each agent has a dedicated, isolated reporting space
- Reports are versioned and never silently overwritten
- The team lead can trace findings back to specific agents
- Historical context is preserved for audit trail

---

## Directory Responsibilities

| Directory | Specialist | Focus Area |
|-----------|------------|------------|
| `rust-backend/` | Rust Backend Specialist | Existing Rust code, backend architecture, services, modules, dependencies, reusable components, migration requirements |
| `translation-providers/` | Translation API Specialist | Translation providers, API implementations, authentication, credential management, request/response handling, error handling |
| `gtk-interface/` | GTK4 Architecture Specialist | UI implementation, GTK4/libadwaita architecture, window management, UI-to-service communication, state management |
| `qa-review/` | QA and Migration Specialist | Tests, build workflow, Tauri/Vue migration, Ubuntu GNOME compatibility, validation strategy, acceptance criteria |

---

## File Structure

```
agent-reports/
├── README.md                    # This file
├── rust-backend/
│   ├── latest.md               # Current report (never silently overwritten)
│   └── history/                # Archived reports (date-based filenames)
├── translation-providers/
│   ├── latest.md
│   └── history/
├── gtk-interface/
│   ├── latest.md
│   └── history/
└── qa-review/
    ├── latest.md
    └── history/
```

---

## Report Lifecycle

### `latest.md`
- Contains the **most recent** report from the assigned agent
- **Never silently overwritten** — before writing a new report, the agent MUST:
  1. Read the existing `latest.md` (if any)
  2. Move it to `history/YYYY-MM-DD_HH-MM-SS.md`
  3. Write the new report to `latest.md`
- If no report exists yet, create `latest.md` marked "No report submitted yet"

### `history/`
- Immutable archive of all previous reports
- Filename format: `YYYY-MM-DD_HH-MM-SS.md` (UTC timestamp when archived)
- Preserves exact content of each submission for audit trail

---

## Mandatory Report Contents

Every agent report must contain:

1. **Task and scope**
2. **Existing architecture**
3. **Exact files and directories inspected**
4. **Current implementation status**
5. **Reusable components**
6. **Missing functionality**
7. **Technical limitations and risks**
8. **Dependencies and integration requirements**
9. **Recommended migration approach**
10. **Open questions and unresolved assumptions**
11. **Verified evidence**
12. **Commands and tests executed** (with actual results and exit status, or explicit statement that none were executed)
13. **Suggested next steps**

---

## Accuracy Requirements

- **Distinguish verified facts** from recommendations and assumptions
- **Include exact file paths** for all findings
- **Do not fabricate test results** — if a test wasn't run, state that explicitly
- **Do not claim a feature is implemented** based only on its name or documentation
- **Clearly identify incomplete investigations**
- **If blocked**, submit a blocker report instead of silently stopping

---

## Team Lead Consolidation

After all four agents submit reports, the team lead will:

1. Read all four `latest.md` reports
2. Compare findings, identify overlaps, conflicts, gaps
3. Produce one consolidated migration report at `docs/migration-inventory.md`
4. Reference the four individual reports by their exact paths

---

## Write Permissions

During the investigation phase, write permission is **strictly limited to** `docs/agent-reports/`. No application source files, configuration, or dependencies may be modified.

---

## Current Status (Initial Setup)

| Agent | `latest.md` Status | `history/` |
|-------|-------------------|------------|
| Rust Backend Specialist | Created (placeholder) | Empty |
| Translation API Specialist | Created (placeholder) | Empty |
| GTK4 Architecture Specialist | Created (placeholder) | Empty |
| QA and Migration Specialist | Created (placeholder) | Empty |

*Placeholders will be replaced with genuine investigation reports upon agent completion.*