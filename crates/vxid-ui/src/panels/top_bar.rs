//! Top application bar: logo, menus (with vector icons on every item), workspace switcher
//! (`Model` / `Animate` / `Render`), quick icon buttons, language selector, and accent toggle.

use egui::{Align, Layout, RichText, Ui};
use glam::UVec3;
use vxid_core::voxel::DEFAULT_DIMENSION;
use vxid_i18n::{t, Language};
use vxid_io::{formats, FormatId};
use vxid_render::ViewPreset;
use vxid_widgets::{
    color_swatch_sized, icon_button, icon_selectable, icon_widget, menu_check_item_icon,
    menu_item_icon, palette, segmented, Accent, Icon, LayoutClass, SegmentItem, ToolTipExt,
};

use crate::actions::Action;
use crate::demo::ExampleModel;
use crate::state::{EditorState, Workspace};

/// Renders the top bar inside a `TopBottomPanel::top`.
pub fn show(ui: &mut Ui, state: &mut EditorState) {
    let layout_class = LayoutClass::of(ui.ctx());
    let is_phone = layout_class == LayoutClass::Phone;
    let is_compact = layout_class.is_compact();
    let draw_workspace_switcher = |ui: &mut Ui, state: &mut EditorState, width: f32| {
        let mut ws = state.workspace;
        let items = [
            SegmentItem::new(
                Workspace::Model,
                Some(Icon::WorkspaceModel),
                t!("workspace.model"),
            )
            .tip_key("workspace.model"),
            SegmentItem::new(
                Workspace::Animate,
                Some(Icon::WorkspaceAnimate),
                t!("workspace.animate"),
            )
            .tip_key("workspace.animate"),
            SegmentItem::new(
                Workspace::Render,
                Some(Icon::WorkspaceRender),
                t!("workspace.render"),
            )
            .tip_key("workspace.render"),
        ];
        let seg_h = vxid_widgets::theme::current(ui.ctx()).metrics().button + 4.0;
        ui.allocate_ui_with_layout(
            egui::vec2(width, seg_h),
            Layout::left_to_right(Align::Center),
            |ui| {
                if segmented(ui, &mut ws, &items) {
                    state.enqueue(Action::SetWorkspace(ws));
                }
            },
        );
    };
    let draw_contents = |ui: &mut Ui, state: &mut EditorState| {
        ui.spacing_mut().item_spacing.x = 4.0;

        // 1. Voxel-ID brand logo + click to open Welcome / About
        let logo_resp =
            icon_widget(ui, Icon::Logo, 22.0).tip_key(Some(Icon::Logo), "app.name", None);
        if logo_resp.clicked() {
            state.show_splash_window = true;
        }

        // 2. Classic menus inline (without egui::menu::bar which expands to full width)
        file_menu(ui, state);
        if !is_phone {
            edit_menu(ui, state);
            view_menu(ui, state);
            select_menu(ui, state);
            animation_menu(ui, state);
            help_menu(ui, state);
        }

        ui.separator();

        // 3. Compact Workspace segmented switcher (Model / Animate / Render)
        // On phones this sits on its own full-width row below to prevent label truncation.
        if !is_phone {
            draw_workspace_switcher(ui, state, 286.0);
        }

        // 3b. One-click Examples dropdown (quick switch between rigged animated models & clean cube)
        ui.menu_button(
            RichText::new(t!("panel.examples"))
                .size(11.5)
                .strong()
                .color(state.settings.accent.color()),
            |ui| {
                if menu_item_icon(ui, Icon::WorkspaceModel, "Cube 10x10x10", None) {
                    state.replace_with_document(crate::demo::build_default_cube_document());
                    ui.close_menu();
                }
                ui.separator();
                for ex in ExampleModel::ALL {
                    let label = format!("{}  ({})", ex.name(), ex.summary());
                    if menu_item_icon(ui, ex.icon(), &label, None) {
                        state.enqueue(Action::LoadExample(ex));
                        ui.close_menu();
                    }
                }
            },
        );

        ui.separator();

        // 4. Quick icon strip (File + Undo/Redo + Rig/Play)
        if !is_phone {
            if icon_button(ui, Icon::New)
                .tip_key(Some(Icon::New), "menu.file.new", Some("Ctrl+N"))
                .clicked()
            {
                state.enqueue(Action::NewProject {
                    size: UVec3::splat(DEFAULT_DIMENSION),
                });
            }
            if icon_button(ui, Icon::Open)
                .tip_key(Some(Icon::Open), "menu.file.open", Some("Ctrl+O"))
                .clicked()
            {
                state.enqueue(Action::OpenProjectDialog);
            }
        }
        if icon_button(ui, Icon::Save)
            .tip_key(Some(Icon::Save), "menu.file.save", Some("Ctrl+S"))
            .clicked()
        {
            state.enqueue(Action::SaveProject);
        }
        if icon_button(ui, Icon::Export)
            .tip_key(Some(Icon::Export), "io.export", None)
            .clicked()
        {
            if state.workspace == Workspace::Render {
                state.enqueue(Action::ExportRenderedPng {
                    sprite_sheet: false,
                });
            } else {
                state.enqueue(Action::ExportDialog(FormatId::Glb));
            }
        }

        ui.separator();

        let can_undo = state.session.history().can_undo();
        ui.add_enabled_ui(can_undo, |ui| {
            if icon_button(ui, Icon::Undo)
                .tip_key(Some(Icon::Undo), "edit.undo", Some("Ctrl+Z"))
                .clicked()
            {
                state.enqueue(Action::Undo);
            }
        });
        let can_redo = state.session.history().can_redo();
        ui.add_enabled_ui(can_redo, |ui| {
            if icon_button(ui, Icon::Redo)
                .tip_key(Some(Icon::Redo), "edit.redo", Some("Ctrl+Y"))
                .clicked()
            {
                state.enqueue(Action::Redo);
            }
        });

        ui.separator();

        if !is_phone {
            if icon_button(ui, Icon::Bone)
                .tip_key(Some(Icon::Bone), "rig.create_part", None)
                .clicked()
            {
                state.enqueue(Action::CreatePartFromSelection);
            }
            if icon_button(ui, Icon::AutoRig)
                .tip_key(Some(Icon::AutoRig), "rig.auto_rig", None)
                .clicked()
            {
                state.enqueue(Action::AutoRig);
            }
        }

        let is_playing = state.player.is_playing();
        let play_icon = if is_playing { Icon::Pause } else { Icon::Play };
        let play_key = if is_playing {
            "anim.pause"
        } else {
            "anim.play"
        };
        if icon_selectable(ui, play_icon, is_playing)
            .tip_key(Some(play_icon), play_key, Some("Space"))
            .clicked()
        {
            state.enqueue(Action::PlayPause);
        }

        // 5. Right-aligned controls: Project name, Accent swatch, Language menu, Shortcuts, Settings
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if icon_selectable_settings(ui, state) {
                state.enqueue(Action::ToggleSettingsWindow);
            }
            if !is_phone
                && icon_button(ui, Icon::Keyboard)
                    .tip_key(Some(Icon::Keyboard), "menu.help.shortcuts", None)
                    .clicked()
            {
                state.enqueue(Action::ToggleShortcutsWindow);
            }

            // Language quick menu
            ui.menu_button(
                RichText::new(state.settings.language.code().to_uppercase())
                    .size(11.0)
                    .strong(),
                |ui| {
                    for lang in Language::ALL {
                        let selected = state.settings.language == lang;
                        let label = format!("{} ({})", lang.native_name(), lang.code());
                        if menu_check_item_icon(ui, Icon::Language, &label, selected, None) {
                            state.enqueue(Action::SetLanguage(lang));
                            ui.close_menu();
                        }
                    }
                },
            )
            .response
            .tip_key(Some(Icon::Language), "settings.language", None);

            if !is_phone {
                // Accent color quick toggle (Cyan / Orange)
                let next_accent = state.settings.accent.other();
                if color_swatch_sized(ui, state.settings.accent.color(), true, 18.0)
                    .tip_key(None, "settings.accent", None)
                    .clicked()
                {
                    state.enqueue(Action::SetAccent(next_accent));
                }
                let _ = Accent::ALL;

                // Project title + dirty indicator
                let dirty_mark = if state.session.is_dirty() { " •" } else { "" };
                ui.label(
                    RichText::new(format!("{}{dirty_mark}", state.session.doc().meta.name))
                        .size(12.0)
                        .color(palette::TEXT_WEAK),
                );
            }
        });
    };

    if is_phone {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(4.0, 4.0);

            // Row 1: Brand, File menu, Examples menu, Language, Settings
            ui.horizontal(|ui| {
                let logo_resp =
                    icon_widget(ui, Icon::Logo, 22.0).tip_key(Some(Icon::Logo), "app.name", None);
                if logo_resp.clicked() {
                    state.show_splash_window = true;
                }
                file_menu(ui, state);
                ui.menu_button(
                    RichText::new(t!("panel.examples"))
                        .size(11.5)
                        .strong()
                        .color(state.settings.accent.color()),
                    |ui| {
                        if menu_item_icon(ui, Icon::WorkspaceModel, "Cube 10x10x10", None) {
                            state.replace_with_document(crate::demo::build_default_cube_document());
                            ui.close_menu();
                        }
                        ui.separator();
                        for ex in ExampleModel::ALL {
                            let label = format!("{}  ({})", ex.name(), ex.summary());
                            if menu_item_icon(ui, ex.icon(), &label, None) {
                                state.enqueue(Action::LoadExample(ex));
                                ui.close_menu();
                            }
                        }
                    },
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if icon_selectable_settings(ui, state) {
                        state.enqueue(Action::ToggleSettingsWindow);
                    }
                    ui.menu_button(
                        RichText::new(state.settings.language.code().to_uppercase())
                            .size(11.0)
                            .strong(),
                        |ui| {
                            for lang in Language::ALL {
                                let selected = state.settings.language == lang;
                                let label = format!("{} ({})", lang.native_name(), lang.code());
                                if menu_check_item_icon(ui, Icon::Language, &label, selected, None)
                                {
                                    state.enqueue(Action::SetLanguage(lang));
                                    ui.close_menu();
                                }
                            }
                        },
                    )
                    .response
                    .tip_key(Some(Icon::Language), "settings.language", None);
                });
            });

            // Row 2: Full-width Workspace switcher (Modelar / Animar / Render) with zero clipping
            let mut ws = state.workspace;
            let items = [
                SegmentItem::new(
                    Workspace::Model,
                    Some(Icon::WorkspaceModel),
                    t!("workspace.model"),
                )
                .tip_key("workspace.model"),
                SegmentItem::new(
                    Workspace::Animate,
                    Some(Icon::WorkspaceAnimate),
                    t!("workspace.animate"),
                )
                .tip_key("workspace.animate"),
                SegmentItem::new(
                    Workspace::Render,
                    Some(Icon::WorkspaceRender),
                    t!("workspace.render"),
                )
                .tip_key("workspace.render"),
            ];
            if segmented(ui, &mut ws, &items) {
                state.enqueue(Action::SetWorkspace(ws));
            }

            // Row 3: Compact quick actions (Save, Export, Undo, Redo, Play)
            ui.horizontal(|ui| {
                if icon_button(ui, Icon::Save)
                    .tip_key(Some(Icon::Save), "menu.file.save", Some("Ctrl+S"))
                    .clicked()
                {
                    state.enqueue(Action::SaveProject);
                }
                if icon_button(ui, Icon::Export)
                    .tip_key(Some(Icon::Export), "io.export", None)
                    .clicked()
                {
                    if state.workspace == Workspace::Render {
                        state.enqueue(Action::ExportRenderedPng {
                            sprite_sheet: false,
                        });
                    } else {
                        state.enqueue(Action::ExportDialog(FormatId::Glb));
                    }
                }
                ui.separator();
                let can_undo = state.session.history().can_undo();
                ui.add_enabled_ui(can_undo, |ui| {
                    if icon_button(ui, Icon::Undo)
                        .tip_key(Some(Icon::Undo), "edit.undo", Some("Ctrl+Z"))
                        .clicked()
                    {
                        state.enqueue(Action::Undo);
                    }
                });
                let can_redo = state.session.history().can_redo();
                ui.add_enabled_ui(can_redo, |ui| {
                    if icon_button(ui, Icon::Redo)
                        .tip_key(Some(Icon::Redo), "edit.redo", Some("Ctrl+Y"))
                        .clicked()
                    {
                        state.enqueue(Action::Redo);
                    }
                });
                ui.separator();
                let is_playing = state.player.is_playing();
                let play_icon = if is_playing { Icon::Pause } else { Icon::Play };
                let play_key = if is_playing {
                    "anim.pause"
                } else {
                    "anim.play"
                };
                if icon_selectable(ui, play_icon, is_playing)
                    .tip_key(Some(play_icon), play_key, Some("Space"))
                    .clicked()
                {
                    state.enqueue(Action::PlayPause);
                }
            });
        });
    } else if is_compact {
        ui.horizontal_wrapped(|ui| draw_contents(ui, state));
    } else {
        ui.horizontal(|ui| draw_contents(ui, state));
    }
}

fn icon_selectable_settings(ui: &mut Ui, state: &EditorState) -> bool {
    icon_selectable(ui, Icon::Settings, state.show_settings_window)
        .tip_key(Some(Icon::Settings), "settings.title", None)
        .clicked()
}

fn file_menu(ui: &mut Ui, state: &mut EditorState) {
    ui.menu_button(t!("menu.file"), |ui| {
        if menu_item_icon(ui, Icon::New, t!("menu.file.new"), Some("Ctrl+N")) {
            state.enqueue(Action::NewProject {
                size: UVec3::splat(DEFAULT_DIMENSION),
            });
            ui.close_menu();
        }
        ui.separator();
        if menu_item_icon(ui, Icon::Open, t!("menu.file.open"), Some("Ctrl+O")) {
            state.enqueue(Action::OpenProjectDialog);
            ui.close_menu();
        }
        if menu_item_icon(ui, Icon::Save, t!("menu.file.save"), Some("Ctrl+S")) {
            state.enqueue(Action::SaveProject);
            ui.close_menu();
        }
        if menu_item_icon(
            ui,
            Icon::SaveAs,
            t!("menu.file.save_as"),
            Some("Ctrl+Shift+S"),
        ) {
            state.enqueue(Action::SaveProjectAsDialog);
            ui.close_menu();
        }
        ui.separator();
        ui.menu_button(t!("menu.file.import"), |ui| {
            for fmt in formats().iter().filter(|f| f.can_import) {
                let ext = fmt.extensions.first().copied().unwrap_or("");
                let label = format!("{} (.{ext})", fmt.name);
                if menu_item_icon(ui, Icon::Import, &label, None) {
                    state.enqueue(Action::ImportDialog(fmt.id));
                    ui.close_menu();
                }
            }
        });
        ui.menu_button(t!("menu.file.export"), |ui| {
            if menu_item_icon(
                ui,
                Icon::WorkspaceRender,
                &format!("{} (.png)", t!("workspace.render")),
                None,
            ) {
                state.enqueue(Action::ExportRenderedPng {
                    sprite_sheet: false,
                });
                ui.close_menu();
            }
            if menu_item_icon(
                ui,
                Icon::Clip,
                &format!("{} Sprite-Sheet (.png)", t!("workspace.render")),
                None,
            ) {
                state.enqueue(Action::ExportRenderedPng { sprite_sheet: true });
                ui.close_menu();
            }
            ui.separator();
            for fmt in formats().iter().filter(|f| f.can_export) {
                let ext = fmt.extensions.first().copied().unwrap_or("");
                let label = format!("{} (.{ext})", fmt.name);
                if menu_item_icon(ui, Icon::Export, &label, None) {
                    state.enqueue(Action::ExportDialog(fmt.id));
                    ui.close_menu();
                }
            }
        });
    });
}

fn edit_menu(ui: &mut Ui, state: &mut EditorState) {
    ui.menu_button(t!("menu.edit"), |ui| {
        ui.add_enabled_ui(state.session.history().can_undo(), |ui| {
            if menu_item_icon(ui, Icon::Undo, t!("menu.edit.undo"), Some("Ctrl+Z")) {
                state.enqueue(Action::Undo);
                ui.close_menu();
            }
        });
        ui.add_enabled_ui(state.session.history().can_redo(), |ui| {
            if menu_item_icon(ui, Icon::Redo, t!("menu.edit.redo"), Some("Ctrl+Y")) {
                state.enqueue(Action::Redo);
                ui.close_menu();
            }
        });
        ui.separator();
        if menu_item_icon(ui, Icon::Cut, t!("menu.edit.cut"), Some("Ctrl+X")) {
            state.enqueue(Action::Cut);
            ui.close_menu();
        }
        if menu_item_icon(ui, Icon::Copy, t!("menu.edit.copy"), Some("Ctrl+C")) {
            state.enqueue(Action::Copy);
            ui.close_menu();
        }
        if menu_item_icon(ui, Icon::Paste, t!("menu.edit.paste"), Some("Ctrl+V")) {
            state.enqueue(Action::Paste);
            ui.close_menu();
        }
        if menu_item_icon(ui, Icon::Trash, t!("menu.edit.delete"), Some("Del")) {
            state.enqueue(Action::DeleteSelection);
            ui.close_menu();
        }
        ui.separator();
        if menu_item_icon(ui, Icon::Settings, t!("menu.edit.preferences"), None) {
            state.enqueue(Action::ToggleSettingsWindow);
            ui.close_menu();
        }
    });
}

fn view_menu(ui: &mut Ui, state: &mut EditorState) {
    ui.menu_button(t!("menu.view"), |ui| {
        let (ortho_icon, ortho_label) = if state.camera.ortho {
            (Icon::Perspective, t!("view.perspective"))
        } else {
            (Icon::Ortho, t!("view.ortho"))
        };
        if menu_item_icon(ui, ortho_icon, ortho_label, Some("5")) {
            state.enqueue(Action::ToggleOrtho);
            ui.close_menu();
        }
        if menu_item_icon(ui, Icon::FrameAll, t!("menu.view.frame_all"), Some("F")) {
            state.enqueue(Action::FrameAll);
            ui.close_menu();
        }
        if menu_item_icon(ui, Icon::Camera, t!("menu.view.reset_camera"), Some("0")) {
            state.enqueue(Action::ResetCamera);
            ui.close_menu();
        }
        ui.separator();
        for (preset, key, sc) in [
            (ViewPreset::Front, "view.front", Some("1")),
            (ViewPreset::Back, "view.back", Some("Ctrl+1")),
            (ViewPreset::Left, "view.left", Some("Ctrl+3")),
            (ViewPreset::Right, "view.right", Some("3")),
            (ViewPreset::Top, "view.top", Some("7")),
            (ViewPreset::Bottom, "view.bottom", Some("Ctrl+7")),
            (ViewPreset::Iso, "view.iso", Some("0")),
        ] {
            if menu_item_icon(ui, Icon::Camera, t!(key), sc) {
                state.enqueue(Action::SetViewPreset(preset));
                ui.close_menu();
            }
        }
        ui.separator();
        if menu_check_item_icon(
            ui,
            Icon::Grid,
            t!("menu.view.toggle_grid"),
            state.settings.show_grid,
            None,
        ) {
            state.enqueue(Action::ToggleGrid);
        }
        if menu_check_item_icon(
            ui,
            Icon::Bounds,
            t!("menu.view.toggle_bounds"),
            state.settings.show_bounds,
            None,
        ) {
            state.enqueue(Action::ToggleBounds);
        }
        if menu_check_item_icon(
            ui,
            Icon::Wireframe,
            t!("menu.view.toggle_wireframe"),
            state.settings.wireframe,
            None,
        ) {
            state.enqueue(Action::ToggleWireframe);
        }
        if menu_check_item_icon(
            ui,
            Icon::Bone,
            t!("rig.show_bones"),
            state.settings.show_bones,
            None,
        ) {
            state.enqueue(Action::ToggleShowBones);
        }
    });
}

fn select_menu(ui: &mut Ui, state: &mut EditorState) {
    ui.menu_button(t!("menu.select"), |ui| {
        if menu_item_icon(ui, Icon::SelectBox, t!("menu.select.all"), Some("Ctrl+A")) {
            state.enqueue(Action::SelectAll);
            ui.close_menu();
        }
        if menu_item_icon(ui, Icon::Select, t!("menu.select.none"), Some("Ctrl+D")) {
            state.enqueue(Action::SelectNone);
            ui.close_menu();
        }
        if menu_item_icon(ui, Icon::Invert, t!("menu.select.invert"), Some("Ctrl+I")) {
            state.enqueue(Action::SelectInvert);
            ui.close_menu();
        }
        ui.separator();
        if menu_item_icon(ui, Icon::ScaleUp, t!("menu.select.grow"), None) {
            state.enqueue(Action::SelectGrow);
            ui.close_menu();
        }
        if menu_item_icon(ui, Icon::ScaleDown, t!("menu.select.shrink"), None) {
            state.enqueue(Action::SelectShrink);
            ui.close_menu();
        }
        if menu_item_icon(ui, Icon::Palette, t!("menu.select.by_color"), None) {
            state.enqueue(Action::SelectByColor(state.active_color));
            ui.close_menu();
        }
    });
}

fn animation_menu(ui: &mut Ui, state: &mut EditorState) {
    ui.menu_button(t!("menu.animation"), |ui| {
        if menu_item_icon(ui, Icon::Play, t!("menu.animation.play"), Some("Space")) {
            state.enqueue(Action::PlayPause);
            ui.close_menu();
        }
        if menu_item_icon(
            ui,
            Icon::KeyframeAdd,
            t!("menu.animation.insert_key"),
            Some("I"),
        ) {
            state.enqueue(Action::InsertKeyframe);
            ui.close_menu();
        }
        if menu_item_icon(
            ui,
            Icon::KeyframeRemove,
            t!("menu.animation.delete_key"),
            Some("Del"),
        ) {
            state.enqueue(Action::DeleteKeyframe);
            ui.close_menu();
        }
        ui.separator();
        if menu_item_icon(ui, Icon::Bone, t!("menu.animation.create_part"), None) {
            state.enqueue(Action::CreatePartFromSelection);
            ui.close_menu();
        }
        if menu_item_icon(ui, Icon::Helper, t!("rig.add_control_point"), None) {
            state.enqueue(Action::AddHelperBone);
            ui.close_menu();
        }
        if menu_item_icon(ui, Icon::AutoRig, t!("menu.animation.auto_rig"), None) {
            state.enqueue(Action::AutoRig);
            ui.close_menu();
        }
        if menu_item_icon(ui, Icon::Undo, t!("rig.reset_pose"), None) {
            state.enqueue(Action::ResetPose);
            ui.close_menu();
        }
        ui.separator();
        if menu_item_icon(ui, Icon::Clip, t!("menu.animation.new_clip"), None) {
            state.enqueue(Action::CreateClip);
            ui.close_menu();
        }
        if menu_item_icon(ui, Icon::Group, t!("anim.new_group"), None) {
            state.enqueue(Action::CreateGroup);
            ui.close_menu();
        }
    });
}

fn help_menu(ui: &mut Ui, state: &mut EditorState) {
    ui.menu_button(t!("menu.help"), |ui| {
        if menu_item_icon(ui, Icon::Keyboard, t!("menu.help.shortcuts"), None) {
            state.enqueue(Action::ToggleShortcutsWindow);
            ui.close_menu();
        }
        if menu_item_icon(ui, Icon::Logo, t!("app.welcome"), None) {
            state.show_splash_window = true;
            ui.close_menu();
        }
        if menu_item_icon(ui, Icon::Info, t!("menu.help.about"), None) {
            state.enqueue(Action::ToggleAboutWindow);
            ui.close_menu();
        }
    });
}
