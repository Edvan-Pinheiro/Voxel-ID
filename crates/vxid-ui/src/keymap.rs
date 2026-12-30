//! Keyboard shortcut translation into [`Action`]s and reference table for the Help dialog.

use egui::{Context, Key};
use vxid_core::voxel::DEFAULT_DIMENSION;
use vxid_render::ViewPreset;

use crate::actions::Action;
use crate::state::{EditorState, ToolKind, Workspace};

/// Entry in the keyboard shortcuts reference dialog.
pub struct ShortcutEntry {
    /// Key combination label (e.g. `"Ctrl+Z"`).
    pub keys: &'static str,
    /// Localization key describing the action.
    pub i18n_key: &'static str,
}

/// Complete list of keyboard shortcuts displayed in the Help → Keyboard Shortcuts dialog.
pub const SHORTCUT_REFERENCE: &[ShortcutEntry] = &[
    ShortcutEntry {
        keys: "Ctrl+N",
        i18n_key: "menu.file.new",
    },
    ShortcutEntry {
        keys: "Ctrl+O",
        i18n_key: "menu.file.open",
    },
    ShortcutEntry {
        keys: "Ctrl+S",
        i18n_key: "menu.file.save",
    },
    ShortcutEntry {
        keys: "Ctrl+Shift+S",
        i18n_key: "menu.file.save_as",
    },
    ShortcutEntry {
        keys: "Ctrl+Z",
        i18n_key: "edit.undo",
    },
    ShortcutEntry {
        keys: "Ctrl+Y / Ctrl+Shift+Z",
        i18n_key: "edit.redo",
    },
    ShortcutEntry {
        keys: "Ctrl+C",
        i18n_key: "edit.copy",
    },
    ShortcutEntry {
        keys: "Ctrl+X",
        i18n_key: "edit.cut",
    },
    ShortcutEntry {
        keys: "Ctrl+V",
        i18n_key: "edit.paste",
    },
    ShortcutEntry {
        keys: "Ctrl+A",
        i18n_key: "menu.select.all",
    },
    ShortcutEntry {
        keys: "Ctrl+D",
        i18n_key: "menu.select.none",
    },
    ShortcutEntry {
        keys: "Ctrl+I",
        i18n_key: "menu.select.invert",
    },
    ShortcutEntry {
        keys: "Delete / X",
        i18n_key: "edit.delete",
    },
    ShortcutEntry {
        keys: "Tab",
        i18n_key: "workspace.animate",
    },
    ShortcutEntry {
        keys: "B",
        i18n_key: "tool.select_box",
    },
    ShortcutEntry {
        keys: "W",
        i18n_key: "tool.magic_wand",
    },
    ShortcutEntry {
        keys: "A",
        i18n_key: "tool.attach",
    },
    ShortcutEntry {
        keys: "E",
        i18n_key: "tool.erase",
    },
    ShortcutEntry {
        keys: "G",
        i18n_key: "tool.paint",
    },
    ShortcutEntry {
        keys: "K",
        i18n_key: "tool.picker",
    },
    ShortcutEntry {
        keys: "M",
        i18n_key: "tool.move",
    },
    ShortcutEntry {
        keys: "R",
        i18n_key: "tool.rotate",
    },
    ShortcutEntry {
        keys: "P",
        i18n_key: "tool.pivot",
    },
    ShortcutEntry {
        keys: "Space",
        i18n_key: "anim.play",
    },
    ShortcutEntry {
        keys: "I",
        i18n_key: "anim.insert_key",
    },
    ShortcutEntry {
        keys: "Left / Right",
        i18n_key: "anim.step_forward",
    },
    ShortcutEntry {
        keys: "1 / 3 / 7 / 0",
        i18n_key: "view.front",
    },
    ShortcutEntry {
        keys: "5",
        i18n_key: "view.ortho",
    },
    ShortcutEntry {
        keys: "F / Home",
        i18n_key: "view.frame_all",
    },
];

/// Polls keyboard shortcuts on `ctx` and enqueues matching [`Action`]s into `state`.
pub fn handle_shortcuts(ctx: &Context, state: &mut EditorState) {
    if ctx.wants_keyboard_input() {
        return;
    }

    ctx.input(|input| {
        let ctrl = input.modifiers.command || input.modifiers.ctrl;
        let shift = input.modifiers.shift;
        let alt = input.modifiers.alt;

        // --- Ctrl / Command shortcuts ---
        if ctrl {
            if input.key_pressed(Key::Z) {
                if shift {
                    state.enqueue(Action::Redo);
                } else {
                    state.enqueue(Action::Undo);
                }
                return;
            }
            if input.key_pressed(Key::Y) {
                state.enqueue(Action::Redo);
                return;
            }
            if input.key_pressed(Key::S) {
                if shift {
                    state.enqueue(Action::SaveProjectAsDialog);
                } else {
                    state.enqueue(Action::SaveProject);
                }
                return;
            }
            if input.key_pressed(Key::O) {
                state.enqueue(Action::OpenProjectDialog);
                return;
            }
            if input.key_pressed(Key::N) {
                state.enqueue(Action::NewProject {
                    size: glam::UVec3::splat(DEFAULT_DIMENSION),
                });
                return;
            }
            if input.key_pressed(Key::C) {
                state.enqueue(Action::Copy);
                return;
            }
            if input.key_pressed(Key::X) {
                state.enqueue(Action::Cut);
                return;
            }
            if input.key_pressed(Key::V) {
                state.enqueue(Action::Paste);
                return;
            }
            if input.key_pressed(Key::A) {
                state.enqueue(Action::SelectAll);
                return;
            }
            if input.key_pressed(Key::D) {
                state.enqueue(Action::SelectNone);
                return;
            }
            if input.key_pressed(Key::I) {
                state.enqueue(Action::SelectInvert);
                return;
            }
            if input.key_pressed(Key::Num1) {
                state.enqueue(Action::SetViewPreset(ViewPreset::Back));
                return;
            }
            if input.key_pressed(Key::Num3) {
                state.enqueue(Action::SetViewPreset(ViewPreset::Left));
                return;
            }
            if input.key_pressed(Key::Num7) {
                state.enqueue(Action::SetViewPreset(ViewPreset::Bottom));
                return;
            }
            return;
        }

        if alt && input.key_pressed(Key::A) {
            state.enqueue(Action::SelectNone);
            return;
        }

        // --- Single-key shortcuts ---
        if input.key_pressed(Key::Tab) {
            let next = match state.workspace {
                Workspace::Model => Workspace::Animate,
                Workspace::Animate => Workspace::Render,
                Workspace::Render => Workspace::Model,
            };
            state.enqueue(Action::SetWorkspace(next));
        }
        if input.key_pressed(Key::Space) {
            state.enqueue(Action::PlayPause);
        }
        if input.key_pressed(Key::Delete) || input.key_pressed(Key::X) {
            state.enqueue(Action::DeleteSelection);
        }
        if input.key_pressed(Key::I) {
            state.enqueue(Action::InsertKeyframe);
        }
        if input.key_pressed(Key::ArrowLeft) {
            state.enqueue(Action::StepFrame(-1));
        }
        if input.key_pressed(Key::ArrowRight) {
            state.enqueue(Action::StepFrame(1));
        }

        // Tool hotkeys
        if input.key_pressed(Key::B) {
            state.enqueue(Action::SetTool(ToolKind::SelectBox));
        }
        if input.key_pressed(Key::W) {
            state.enqueue(Action::SetTool(ToolKind::MagicWand));
        }
        if input.key_pressed(Key::A) {
            state.enqueue(Action::SetTool(ToolKind::Attach));
        }
        if input.key_pressed(Key::E) {
            state.enqueue(Action::SetTool(ToolKind::Erase));
        }
        if input.key_pressed(Key::G) {
            state.enqueue(Action::SetTool(ToolKind::Paint));
        }
        if input.key_pressed(Key::K) {
            state.enqueue(Action::SetTool(ToolKind::Picker));
        }
        if input.key_pressed(Key::M) {
            state.enqueue(Action::SetTool(ToolKind::MoveVoxels));
        }
        if input.key_pressed(Key::R) {
            state.enqueue(Action::SetTool(ToolKind::PoseBone));
        }
        if input.key_pressed(Key::P) {
            state.enqueue(Action::SetTool(ToolKind::MovePivot));
        }

        // View presets (Numpad / number row)
        if input.key_pressed(Key::Num1) {
            state.enqueue(Action::SetViewPreset(ViewPreset::Front));
        }
        if input.key_pressed(Key::Num3) {
            state.enqueue(Action::SetViewPreset(ViewPreset::Right));
        }
        if input.key_pressed(Key::Num7) {
            state.enqueue(Action::SetViewPreset(ViewPreset::Top));
        }
        if input.key_pressed(Key::Num0) {
            state.enqueue(Action::SetViewPreset(ViewPreset::Iso));
        }
        if input.key_pressed(Key::Num5) {
            state.enqueue(Action::ToggleOrtho);
        }
        if input.key_pressed(Key::F)
            || input.key_pressed(Key::Home)
            || input.key_pressed(Key::Period)
        {
            state.enqueue(Action::FrameAll);
        }
    });
}
