---
version: 1
slug: "assets-board-html"
primary_target: "assets/board.html"
related_targets: ["assets/task.html","assets/app.css"]
---

# Board and task dashboard

Scope: `/` (board) and `/tasks/{id}` (task dashboard). Mode: Operate.
Audience: a developer glancing at a side monitor while agents work; dozens of cards. Task: see what is queued, moving, finished; clear finished work (per strip, or Clear bay with undo).

## Direction contract

THESIS: Tasks are flight progress strips moved bay to bay by agents. It refuses the soft rounded-card kanban with pill badges: every task is one ruled row of fixed fields, read at a glance.

OWN-WORLD: Slate board (#2b3238 family) with recessed bays; pale strip stock (#f4f1e8) with hairline field rules; the number field printed in the agent's strip colour (blue, pink, green, lilac, teal, olive, hashed per agent; buff and peach dropped because they read too close to the reserved amber). Amber is reserved for in-progress only. Tabular mono for every figure. DONE strips read as handed off: dimmed, title struck.

STORY: Visitor sees three bays with large counts, reads what is moving from the amber IN-PROGRESS bay (each strip shows the agent's latest action), drags strips between bays, opens a strip for its timeline, removes finished strips singly or with Clear bay, and can undo for a few seconds.

FIRST VIEWPORT: Slim dark top bar (name, project/agent filters, live state). Below, three bays filling the width, IN-PROGRESS slightly wider; bay headers carry the count in large mono and the bay name in tracked caps; Clear bay sits alone at DONE's far right. Strips: number field | title + latest activity | agent/project | age.

FORM: Flight Strip Board, position 5 of my ordered list (assigned); seed:b23782778de146c2. Signature move: strips are offset into the bay when in progress (ATC "cocked" strip) with an amber outline, and a strip that changes bay slides in.

FINISH: unreviewed and undocumented is unfinished; this build ends with the finish review, the verdict, DESIGN.md, and every shipping raster carrying its provenance
