# Voxel-ID — Architecture

> 100% Rust · egui + wgpu · native (Windows/Linux/macOS), Web (WASM), Android, iOS.

## 1. Layered workspace

```mermaid
flowchart TD
    app["apps/voxel-id (entry points)"] --> ui["vxid-ui (editor)"]
    ui --> widgets["vxid-widgets (theme, animated vector icons)"]
    ui --> i18n["vxid-i18n"]
    ui --> render["vxid-render (wgpu)"]
    ui --> io["vxid-io (formats)"]
    ui --> tools["vxid-tools (brushes, ops)"]
    ui --> doc["vxid-doc (Document + commands)"]
    render --> mesh["vxid-mesh (greedy + AO)"]
    io --> mesh
    io --> doc
    doc --> anim["vxid-anim (rig, F-Curves, clips)"]
    tools --> core["vxid-core"]
    mesh --> core
    anim --> core
    doc --> core
```

Rules:
* A crate only depends on crates **below** it. `core`, `anim`, `doc`, `mesh`, `tools`
  and `io` have **no GUI / GPU dependency** — they compile and test headless and on any target.
* `#![forbid(unsafe_code)]` in all domain crates.
* Every feature has a dedicated integration test file in `crates/<crate>/tests/`.

## 2. Design patterns

| Pattern | Where | Why |
|---|---|---|
| **Newtype IDs** | `define_id!` (`BoneId`, `ClipId`, `GroupId`) | Type-safe, zero-cost identifiers |
| **Command** | `vxid_core::command::{Command, History}` | Unlimited undo/redo with memory budget |
| **Composite** | `CompoundCommand` | Multi-step operations as one undo step |
| **Memento** | `vxid_doc::commands::Snapshot<S>` + lens fns | Generic undo for rig / library / palette / selection |
| **Observer** | `EventBus<DocEvent>` (queued) | Renderer & UI react to changes without `Rc<RefCell>` webs |
| **Facade** | `vxid_doc::Session` | Intention-revealing API (`create_part_from_selection`, `insert_keys`…) |
| **Strategy** | brushes / tools (`vxid-tools`), exporters (`vxid-io`) | Add tools & formats without touching callers |
| **Registry** | format registry, icon registry, tool registry | Discoverable, data-driven menus |
| **State** | `vxid_anim::Player` (Stopped / Playing / Paused), tool interaction | Explicit state machines |
| **Builder** | `Keyframe::with_*`, export options | Readable configuration |
| **Adapter** | platform file service (native `rfd` / web download) | Same API on every platform |
| **Aggregate root (DDD)** | `vxid_doc::Document` | One owner of all persistent state |

## 3. Data model

* **Voxels**: sparse `HashMap<IVec3, Chunk>`; chunk = 16³ colors (4 KiB) + lazily allocated
  16-bit *part ids* (animation ownership). Empty chunks are freed. Z is up.
* **Palette**: 256 RGBA + material (diffuse / metal / glass / emissive). Index 0 = empty.
* **Selection**: chunked bit-set (`VoxelMask`, 512 B per chunk) with word-level set ops.
* **Diff**: `position → (before, after)`; tools produce diffs, never mutate.
* **Rig**: bones with pivot (anchor), parent, kind (`Part` owns voxels, `Helper` = control point).
* **Animation**: clip = tracks of per-channel F-Curves (Loc/Rot/Scale XYZ); keys with
  Constant/Linear/Bézier/Penner easings and Blender handle types. Library = clips + groups.

## 4. Rendering pipeline (vxid-render)

1. `DocEvent::ChunksChanged` → re-mesh only dirty chunks (greedy + AO), per part.
2. Vertex = 12 bytes (`i16x4` position + `u8x4` normal/color/AO/flags); palette is a 256×1
   texture → recoloring never re-meshes.
3. Animated parts are separate meshes drawn with a per-part matrix (dynamic uniform offset):
   **playback costs zero re-meshing**.
4. Offscreen MSAA color + depth target rendered in the egui-wgpu callback, then composited
   into the viewport rect. Infinite Blender-style grid, bounds box, selection & hover overlays.
5. WGSL shaders compatible with WebGPU and WebGL2.

## 5. Formats (vxid-io)

`.vxid` (native, compressed, versioned) · `.vox` import/export (full RIFF chunk set, scene
graph, materials, baked animation frames) · `.glb`/`.gltf` (nodes per bone + animations) ·
`.usda` (animated xform time samples) · `.obj`+`.mtl` · `.ply` · `.png` import (pixel→voxel,
heightmap, palette) and palette export.

## 6. Reverse engineering note

The `.vox` format is openly documented by its author (github.com/ephtracy/voxel-model).
Voxel-ID implements it from that public specification and from observable behaviour of the
application; the proprietary binary is not decompiled.

