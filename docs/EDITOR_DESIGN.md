# Voxel-ID — Editor (vxid-ui) Design

The editor crate turns the headless crates into the application. It follows a
**unidirectional data flow**: widgets never mutate the document directly; they emit
[`Action`]s which are dispatched centrally (Command pattern at UI level). All persistent
changes go through `vxid_doc::Session` (undoable).

```mermaid
flowchart LR
    input["Keyboard / Mouse / Touch"] --> keymap["Keymap"]
    panels["Panels & Menus"] --> actions["Action queue"]
    keymap --> actions
    viewport["Viewport tool input"] --> session
    actions --> dispatch["dispatch()"]
    dispatch --> session["Session (doc + history)"]
    session --> events["DocEvent queue"]
    events --> renderer["ViewportRenderer.sync_*"]
    player["Player.tick"] --> pose["Pose"] --> renderer
```

## Module layout

```
crates/vxid-ui/src/
├── lib.rs              VoxelIdApp, native_options(), web_options(), APP_ID (stable contract)
├── app.rs              frame loop orchestration
├── state/              EditorState, Settings (persisted), ViewState, AnimUiState, UiState
├── actions.rs          enum Action + ActionInfo registry (icon, label key, tip key, shortcut)
├── keymap.rs           shortcut → Action (Blender-like defaults)
├── input/              navigation (Blender / MagicaVoxel presets, touch gestures), tool input state machine
├── tools/              ToolKind registry, adapters to vxid-tools, pose / pivot gizmos
├── panels/             top_bar, toolbar, palette, viewport, outliner, properties, timeline,
│                       library, status_bar, settings, dialogs, toasts, command_search
├── platform/           PlatformServices adapter: native (rfd) / web (rfd async + download)
└── layout.rs           responsive layout: Desktop / Tablet / Phone
```

## Frame loop (app.rs)

1. Apply settings changes (theme, language, UI scale) only when they change.
2. Poll async platform results (opened files, finished saves).
3. Translate shortcuts into actions.
4. Draw panels (they push actions). Draw the viewport: camera navigation, tool interaction,
   2D overlays (navigation gizmo, bone pivots, pose gizmo).
5. `player.tick(dt)` → evaluate active clip → overlay interactive pose edits.
6. Dispatch queued actions.
7. Drain `DocEvent`s → `ViewportRenderer::sync_*` through `frame.wgpu_render_state()`.
8. Request repaint while playing / animating / camera transitions.

## Workspaces

| Workspace | Left | Center | Right | Bottom |
|---|---|---|---|---|
| **Model** | tool bar + palette | viewport | outliner + properties (tool, edit ops, generators, model size) | status bar |
| **Animate** | tool bar (select, pivot, move, rotate, scale, part, helper, auto-rig) | viewport | outliner (bones) + properties (bone, pose, keys) | timeline/dope sheet + animation library |

Phone layout: single viewport + bottom icon tab bar opening drawers (tools, palette,
properties, timeline/library); touch navigation (1 finger = tool / orbit with toggle,
2 fingers = pan + pinch zoom).

## Animation workflow

1. Select voxels (box / wand) → **Make part** → bone with automatic pivot (contact surface).
2. Pivot tool: drag the anchor in the viewport or edit numerically; **Add control point**
   creates helper bones; **Auto-rig** recomputes hierarchy and pivots; parent editable in the
   outliner (drag & drop) and in bone properties.
3. Pose: click a part in the viewport → move / rotate / scale gizmo around its pivot.
4. `I` inserts keys (Loc/Rot/Scale) at the current frame; auto-key toggle.
5. Timeline: diamonds per bone; drag keys, delete, interpolation & easing menu.
6. Library: groups (folders) of named clips; ▶ on a clip plays it, ▶ on a group plays the
   playlist; add / rename / duplicate / delete / move between groups.

