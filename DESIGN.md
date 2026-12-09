---
name: Stripboard
description: A live flight-strip board for AI agent work; tasks are ruled paper strips moved bay to bay.
colors:
  board: "#2b3238"
  board-deep: "#232a2f"
  bay: "#323a41"
  bay-rule: "#3d464e"
  board-ink: "#e8e6df"
  board-muted: "#a3acb3"
  control-rule: "#4a545c"
  stock: "#f4f1e8"
  stock-done: "#dcd8cd"
  stock-rule: "#d3cdbd"
  ink: "#1d2226"
  ink-muted: "#5c6166"
  ink-done: "#4a4f54"
  active: "#e3b23c"
  active-ink: "#7a5508"
  live: "#8fd1ad"
  danger: "#c4453c"
  danger-ink: "#ffffff"
  focus: "#9cc3ff"
  tint-none: "#e2e4e6"
  tint-none-ink: "#3d4449"
  tint-blue: "#9dbff0"
  tint-blue-ink: "#153d73"
  tint-pink: "#f0a6b8"
  tint-pink-ink: "#6e1f36"
  tint-green: "#9fd8ae"
  tint-green-ink: "#1b5230"
  tint-lilac: "#c3b1ea"
  tint-lilac-ink: "#3f2a73"
  tint-teal: "#8fd3cf"
  tint-teal-ink: "#164f4b"
  tint-olive: "#c9d18a"
  tint-olive-ink: "#454c12"
typography:
  display:
    fontFamily: "ui-monospace, SF Mono, SFMono-Regular, Menlo, Consolas, monospace"
    fontSize: "22px"
    fontWeight: 600
    lineHeight: 1
    letterSpacing: "0em"
    fontFeature: "tnum"
  headline:
    fontFamily: "-apple-system, BlinkMacSystemFont, Segoe UI, Helvetica Neue, Arial, sans-serif"
    fontSize: "22px"
    fontWeight: 650
    lineHeight: 1.25
    letterSpacing: "-0.01em"
  title:
    fontFamily: "-apple-system, BlinkMacSystemFont, Segoe UI, Helvetica Neue, Arial, sans-serif"
    fontSize: "13.5px"
    fontWeight: 600
    lineHeight: 1.3
  body:
    fontFamily: "-apple-system, BlinkMacSystemFont, Segoe UI, Helvetica Neue, Arial, sans-serif"
    fontSize: "14px"
    fontWeight: 400
    lineHeight: 1.4
  body-small:
    fontFamily: "-apple-system, BlinkMacSystemFont, Segoe UI, Helvetica Neue, Arial, sans-serif"
    fontSize: "11.5px"
    fontWeight: 400
    lineHeight: 1.3
  label:
    fontFamily: "-apple-system, BlinkMacSystemFont, Segoe UI, Helvetica Neue, Arial, sans-serif"
    fontSize: "12px"
    fontWeight: 650
    letterSpacing: "0.14em"
  label-control:
    fontFamily: "-apple-system, BlinkMacSystemFont, Segoe UI, Helvetica Neue, Arial, sans-serif"
    fontSize: "12.5px"
    fontWeight: 600
    letterSpacing: "0.02em"
  number:
    fontFamily: "ui-monospace, SF Mono, SFMono-Regular, Menlo, Consolas, monospace"
    fontSize: "12.5px"
    fontWeight: 600
    lineHeight: 1
    fontFeature: "tnum"
  data:
    fontFamily: "ui-monospace, SF Mono, SFMono-Regular, Menlo, Consolas, monospace"
    fontSize: "12px"
    fontWeight: 400
    lineHeight: 1.3
    fontFeature: "tnum"
rounded:
  strip: "2px"
  bay: "3px"
  control: "4px"
spacing:
  strip-gap: "6px"
  cell-y: "7px"
  cell-x: "9px"
  bay-inset: "10px"
  bay-header: "14px"
  board-gap: "18px"
  gutter: "24px"
  gutter-narrow: "16px"
components:
  button:
    backgroundColor: "transparent"
    textColor: "{colors.board-ink}"
    typography: "{typography.label-control}"
    rounded: "{rounded.control}"
    padding: "4px 11px"
    height: "30px"
  button-danger-hover:
    backgroundColor: "{colors.danger}"
    textColor: "{colors.danger-ink}"
    rounded: "{rounded.control}"
  button-on-stock:
    backgroundColor: "transparent"
    textColor: "{colors.ink}"
    rounded: "{rounded.control}"
    height: "40px"
  button-on-stock-hover:
    backgroundColor: "{colors.ink}"
    textColor: "{colors.stock}"
  select:
    backgroundColor: "{colors.board-deep}"
    textColor: "{colors.board-ink}"
    rounded: "{rounded.control}"
    padding: "5px 30px 5px 10px"
  topbar:
    backgroundColor: "{colors.board-deep}"
    textColor: "{colors.board-ink}"
    padding: "8px 24px"
    height: "52px"
  bay:
    backgroundColor: "{colors.bay}"
    textColor: "{colors.board-ink}"
    rounded: "{rounded.bay}"
  bay-count:
    textColor: "{colors.board-ink}"
    typography: "{typography.display}"
  bay-count-active:
    textColor: "{colors.active}"
    typography: "{typography.display}"
  strip:
    backgroundColor: "{colors.stock}"
    textColor: "{colors.ink}"
    typography: "{typography.title}"
    rounded: "{rounded.strip}"
    height: "44px"
  strip-done:
    backgroundColor: "{colors.stock-done}"
    textColor: "{colors.ink-done}"
    rounded: "{rounded.strip}"
  number-field:
    backgroundColor: "{colors.tint-none}"
    textColor: "{colors.tint-none-ink}"
    typography: "{typography.number}"
    width: "54px"
  sheet:
    backgroundColor: "{colors.stock}"
    textColor: "{colors.ink}"
    rounded: "{rounded.strip}"
    padding: "16px 20px 18px"
  status-pressed:
    backgroundColor: "{colors.ink}"
    textColor: "{colors.stock}"
    padding: "6px 14px"
  status-pressed-active:
    backgroundColor: "{colors.active}"
    textColor: "{colors.ink}"
    padding: "6px 14px"
  toast:
    backgroundColor: "{colors.stock}"
    textColor: "{colors.ink}"
    rounded: "{rounded.control}"
    padding: "10px 10px 10px 16px"
  toast-error:
    backgroundColor: "{colors.danger}"
    textColor: "{colors.danger-ink}"
    rounded: "{rounded.control}"
---

# Design System: Stripboard

## Overview

**Creative North Star: "The Flight Strip Board"**

Every task is a flight progress strip: a pale, ruled paper slip with fixed fields, slotted into one of three recessed slate bays (TO-DO, IN-PROGRESS, DONE). Agents move strips bay to bay; the developer reads the board from across the desk the way a controller reads a strip bay, by position, colour of the number field, and the one amber outline that says "moving now". The system refuses the soft rounded-card kanban with pill badges: a task is one ruled row of fixed fields, read at a glance.

The world is two materials. The board is dark, cool slate, built in a few close steps (board, deep board, bay, rule) so depth reads as recess rather than lift. The strips are warm off-white stock with hairline field rules, printed in near-black ink. Colour is rationed: a family of pale agent tints prints only the number field, amber belongs to in-progress work, red appears only under a pointer about to delete something. Every figure (task numbers, counts, ages, timestamps) is set in tabular mono so columns of numbers hold still while the board updates live.

Density is high and deliberate: 44px strips, 6px between them, dozens per bay without scrolling chrome. Motion is small and causal: a strip that changes bay slides in from the left, a removed strip leaves at once and an undo toast burns down a fuse.

**Key Characteristics:**
- Dark slate board with recessed bays; pale warm strip stock with hairline field rules.
- Fixed strip anatomy: number field | title + latest activity | agent / project | age.
- The number field is printed in a per-agent tint, hashed from the agent name.
- Amber means in progress: outline, count, age, pressed status. Nothing else is amber.
- Tabular mono for every figure; tracked caps for bay and section names.
- Square-shouldered geometry: 2-4px corners, no pills, no floating cards.

## Colors

Two materials (cool slate board, warm paper stock) plus a rationed set of signal colours.

### Primary
- **Controller Amber** (`active`): the in-progress signal. The 2px inset outline on an in-progress strip and the enlarged task plate, the IN-PROGRESS bay count, the pressed IN-PROGRESS status button, and the text-selection highlight.
- **Amber Ink** (`active-ink`): the age figure on an in-progress strip, where amber must sit on pale stock and still read as text.

### Secondary
- **Agent Strip Tints** (`tint-blue`, `tint-pink`, `tint-green`, `tint-lilac`, `tint-teal`, `tint-olive`, each with its `-ink` pair): the number field's paper and print colour, chosen by hashing the agent name, so one agent's strips share a colour across bays. **Unassigned Grey** (`tint-none` / `tint-none-ink`) prints the number field when a task has no agent. DONE strips desaturate the tint (saturate .55) rather than swapping it.

### Tertiary
- **Live Green** (`live`): the connection dot and "Live" label in the top bar, with a faint 3px halo. Used for nothing else.
- **Scrub Red** (`danger` / `danger-ink`): destructive intent only. It fills the Clear all and Delete task buttons and a DONE strip's remove field on hover, and fills the toast when a removal fails. It never appears at rest.
- **Focus Blue** (`focus`): the 2px keyboard focus ring everywhere.

### Neutral
- **Slate Board** (`board`): page background behind everything.
- **Deep Slate** (`board-deep`): the sticky top bar and select fields, a step darker than the board.
- **Bay Slate** (`bay`): the recessed bays and the task dashboard's details panel.
- **Bay Rule** (`bay-rule`): the 1px inset rule around bays and the top bar's bottom edge.
- **Control Rule** (`control-rule`): borders of buttons and selects, dashed empty-bay outline, scrollbar thumb.
- **Board Ink** (`board-ink`) / **Board Muted** (`board-muted`): text on slate; muted carries bay names, metadata labels, and the offline indicator.
- **Strip Stock** (`stock`): the paper of every strip, sheet, plate, and toast.
- **Handed-off Stock** (`stock-done`): DONE strips, a duller grey-buff.
- **Field Rule** (`stock-rule`): hairlines between strip fields, timeline rows, and on-stock control borders.
- **Strip Ink** (`ink`), **Strip Muted** (`ink-muted`), **Done Ink** (`ink-done`): text on stock; done ink plus a strike-through marks a handed-off title.

### Named Rules
**The Amber Is Moving Rule.** Amber marks in-progress work and nothing else. If an element is amber, an agent is working on it right now. (Text selection is the one built exception.)

**The Printed Number Rule.** Agent colour lives only in the number field. Strip stock is never tinted, and tints never become bay, badge, or border colours.

**The Red Under The Hand Rule.** Red appears only on hover or focus of a destructive control, or on a failure toast. A board at rest has no red on it.

## Typography

**Body Font:** the system sans stack (-apple-system, Segoe UI, Helvetica Neue, Arial)
**Label/Mono Font:** the system mono stack (ui-monospace, SF Mono, Menlo, Consolas)

**Character:** Plain operational type, like the print on a strip. The sans does the words; the mono does every figure and every machine string (task numbers, counts, ages, timestamps, latest tool activity, session IDs, API paths). The UI ships with no external network dependencies, so both are system stacks.

### Hierarchy
- **Display** (mono 600, 22px, line-height 1, tabular): the bay counts. Large enough to read from across the desk.
- **Headline** (sans 650, 22px, 1.25, -0.01em, balanced wrap): the task title on the dashboard plate.
- **Title** (sans 600, 13.5px, 1.3): the strip title; struck through in DONE.
- **Body** (sans 400, 14px, 1.4): default text; task descriptions open up to 1.55 line-height and a 72ch measure.
- **Body Small** (sans 11.5px, 1.3): the strip's agent / project field (agent in 600 ink, project muted).
- **Label** (sans 650, 12px, 0.14em tracking, upper case by content): bay names (TO-DO, IN-PROGRESS, DONE) and sheet section names (DESCRIPTION, ACTIVITY, DETAILS, at 11.5px). Status buttons and timeline event kinds use the same tracked-caps voice at 10.5-11.5px, 0.1em.
- **Number** (mono 600, 12.5px, tabular): the number field on a strip; 18px on the dashboard plate.
- **Data** (mono 12px, tabular): ages, timeline times, details values; 11.5px for a strip's latest-activity line, 11px 0.06em upper case for timeline day breaks.

### Named Rules
**The Tabular Figures Rule.** Every number on screen is mono with tabular figures. A figure set in the sans is a bug.

**The Caps Are Names Rule.** Tracked caps name a bay, a section, a status, or an event kind. They are never used as decoration above another heading.

## Layout

The board is a three-column grid filling the viewport under a 52px sticky top bar: columns 1fr / 1.15fr / 1fr (IN-PROGRESS slightly wider), 18px gaps, 18px top and 24px side and bottom padding, height locked to the viewport so each bay scrolls its own strips. Bays are container-query containers: below 400px of bay width a strip folds its agent/project field under the title. Below 860px the board stacks to one column, bays grow to content, and side gutters drop to 16px.

The strip is a fixed grid: 54px number field, flexible title/activity body, 112px agent/project field, 44px right-aligned age, plus a 36px remove field on DONE strips. Fields are separated by 1px field rules and padded 7px by 9px. Strips sit 6px apart inside a 10px bay inset.

The task dashboard centres at 1120px max: a flexible left column of stacked sheets (plate, description, activity) and a 300px sticky details panel set in bay slate, 20px apart; it stacks to one column below 860px. The plate is the strip enlarged: 96px number field (64px narrow) beside the title block.

## Elevation & Depth

Depth is recess, not lift. The board steps darker for the top bar and lighter for the bays, and bays are drawn with a 1px inset rule so they read as slots cut into the board. Strips and sheets sit on that surface with only a paper-thin contact shadow. The one real lift is the undo toast, which floats above everything because it is transient.

### Shadow Vocabulary
- **Strip contact** (`0 1px 2px rgba(0,0,0,.25)`): every strip at rest.
- **Sheet contact** (`0 1px 3px rgba(0,0,0,.3)`): dashboard sheets and the plate.
- **Bay inset** (`inset 0 0 0 1px` bay rule): bays and the details panel; becomes a 2px stock-coloured inset when a strip is dragged over the bay.
- **Active outline** (`inset 0 0 0 2px` amber, plus contact): in-progress strip and plate.
- **Toast lift** (`0 10px 30px rgba(0,0,0,.35), 0 2px 6px rgba(0,0,0,.25)`): the undo / error toast only.

### Named Rules
**The Slotted Not Floating Rule.** Strips sit in bays; they do not hover above them. Hover adds a 1px muted ink ring, never a bigger shadow.

## Shapes

Square-shouldered and ruled. Strips, sheets, and the plate have barely-softened 2px corners; bays and the note field 3px; buttons, selects, the segmented status control, and the toast 4px. The only circle is the 7px live dot. Inside a strip, shape comes from 1px vertical field rules rather than from containers; the number field takes the strip's left corners, the remove field its right corners. Empty bays show a dashed 1px control-rule outline with a sentence of guidance.

### Named Rules
**The No Pills Rule.** Nothing is fully rounded except the live dot. State is shown by strip treatment (outline, offset, dimming, strike), never by a pill badge.

## Components

### Buttons
Quiet outlined controls that wake on hover.
- **Shape:** gently squared (4px), 30px minimum height, 4px 11px padding, label-control type.
- **Default (on slate):** transparent with a control-rule border and board ink. Hover: border goes to board ink with a 4% white wash; active: 8% wash; disabled: 45% opacity.
- **Danger:** looks like the default at rest; on hover it fills Scrub Red with white text (Clear all in the DONE bay header, Delete task in the dashboard's danger zone, with a trash icon).
- **On stock:** inside sheets and the toast the border becomes ink (or field rule) and the text ink; the Add note button fills ink with stock text on hover, 40px tall to match the note field.
- **Icons:** 16px inline SVG strokes at 1.8 weight, round caps, inheriting text colour.

### Segmented Status Control
The dashboard's TO-DO / IN-PROGRESS / DONE switch: one 4px-cornered field-rule frame divided by field rules, tracked-caps 11.5px labels. The pressed state fills ink with stock text; pressed IN-PROGRESS fills amber with ink text. Below 860px it spans the full width in three equal cells.

### Selects
Deep-slate fields with a control-rule border, 4px corners, 13px text and a drawn chevron. Hover lifts the border to board muted; a field with an active filter keeps a board-ink border so the filtered state is visible at a glance.

### Inputs / Fields
The note field is a slightly brighter paper than the stock, field-rule border, 3px corners, 9px 11px padding, vertical resize from 40px to 240px. Focus replaces the border with the 2px focus-blue ring.

### Navigation
A 52px sticky top bar in deep slate with a bay-rule bottom edge: the product name (15px, 650) and the project and agent filters on the left, the live indicator on the right. On the dashboard the name is replaced by a back link ("Board" with a chevron) whose hover is a bay-slate wash. The live indicator is mono 12px with a 7px dot: muted when offline or reconnecting, Live Green with a faint halo when connected.

### Flight Strip (signature)
The task as one ruled row on stock: number field (agent tint) | title, plus the latest tool activity in mono for in-progress strips | agent in bold over project | age in mono. The title link covers the whole strip; the strip is also the drag handle.
- **In progress:** cocked 8px into the bay with a 2px amber inset outline; age printed in amber ink, 600.
- **Done:** handed-off stock, title in done ink and struck through, tint desaturated, and a 36px remove field at the right end that sits at 55% opacity until the strip is hovered, then fills red under the pointer.
- **Arrival:** a strip that changes bay slides in from 14px left with a fading stock-coloured halo (0.45s, expo-out ease).
- **Dragging:** 50% opacity; the target bay's inset rule turns to a 2px stock line.
- **Focus:** a 2px focus-blue ring around the whole strip (outside the amber outline when active).

### Bay
A recessed slate slot with a header of large mono count beside the tracked-caps bay name. The IN-PROGRESS count is amber. The DONE header carries Clear all at its far right. Bays scroll their own strips.

### Sheet and Plate
On the dashboard every content block is a sheet of strip stock with sheet contact shadow, 16px 20px 18px padding, and a tracked-caps section name. The plate is the strip enlarged: tinted number field, headline title, agent and project, and the segmented status control; in progress it carries the same amber outline as its strip. The timeline is a ruled list: mono time, tracked-caps event kind, message (mono for tool events, 500 weight for notes), with mono day breaks.

### Undo Toast
A strip-stock slip fixed bottom-centre with toast lift: message, an outlined Undo button with icon, and a 3px muted-ink fuse along the bottom edge that shrinks linearly over the 6-second undo window. It rises 16px into place; a failed removal turns it Scrub Red without the Undo button.

## Do's and Don'ts

### Do:
- **Do** build every task view from the strip anatomy: number field, title/activity, agent/project, age, separated by 1px field rules.
- **Do** print agent identity only in the number field, using the hashed tint pairs.
- **Do** keep amber for in-progress state: outline, count, age, pressed status.
- **Do** set every figure and machine string in mono with tabular figures.
- **Do** show depth by recess (slate steps and 1px inset rules) and give strips only the contact shadow.
- **Do** make deletion immediate and reversible: remove at once, offer Undo in the toast, send the request after the window.
- **Do** keep motion causal and short (0.15s state transitions, 0.2-0.45s expo-out movement) and honour reduced motion by zeroing durations.

### Don't:
- **Don't** use soft rounded cards or pill badges for tasks or status; corners stay at 2-4px.
- **Don't** use amber for anything that is not in progress, or red for anything that is not about to be destroyed.
- **Don't** tint the strip stock, a bay, or a border with an agent colour.
- **Don't** lift strips with larger shadows on hover or drag; they are slotted, not floating.
- **Don't** set counts, ages, or IDs in the proportional sans.
- **Don't** add a confirm dialog for removal; the undo window replaces it.
