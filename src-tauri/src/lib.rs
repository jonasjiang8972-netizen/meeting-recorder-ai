//! Meeting Recorder AI — desktop app (Tauri 2).

mod ai_cmds;
pub mod audio;
mod cleanup;
mod commands;
#[cfg(test)]
mod hang_tests;
mod import;
mod keychain;
mod live;
mod logfile;
mod local_ai;
mod selfcheck;
mod speakers;
mod models;
mod overlay;
mod push_cmds;
pub mod recorder;
mod state;
mod tray;
mod voices;

use tauri::{Emitter, Manager};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // Global shortcut (F-01): Cmd/Ctrl + Shift + R toggles recording.
    #[cfg(target_os = "macos")]
    let toggle = Shortcut::new(Some(Modifiers::SHIFT | Modifiers::SUPER), Code::KeyR);
    #[cfg(not(target_os = "macos"))]
    let toggle = Shortcut::new(Some(Modifiers::SHIFT | Modifiers::CONTROL), Code::KeyR);

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(move |app, sc, ev| {
                    if sc == &toggle && ev.state() == ShortcutState::Pressed {
                        let _ = app.emit("toggle-recording", ());
                        tray::show_main(app);
                    }
                })
                .build(),
        )
        .setup(move |app| {
            let data_dir = app.path().app_data_dir()?;
            logfile::init(&data_dir);
            tracing::info!("version {} started", app.package_info().version);
            let state = state::AppState::init(data_dir)?;
            app.manage(state);
            #[cfg(windows)]
            logfile::watch_window(app.handle());
            tray::setup(app.handle())?;
            if let Err(e) = app.global_shortcut().register(toggle) {
                tracing::warn!("global shortcut unavailable: {e}");
            }
            if let Err(e) = mra_core::push::log_recover(&app.state::<state::AppState>().db.lock().unwrap()) {
                tracing::warn!("push history: {e:#}");
            }
            commands::resume_unfinished(app.handle());
            // Audio cleanup (F-47): now and once a day.
            let handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                loop {
                    let h = handle.clone();
                    let _ = tauri::async_runtime::spawn_blocking(move || {
                        if let Err(e) = cleanup::run(&h.state::<state::AppState>()) {
                            tracing::warn!("audio cleanup: {e:#}");
                        }
                    })
                    .await;
                    tokio::time::sleep(std::time::Duration::from_secs(86_400)).await;
                }
            });
            // Retry meetings queued for the network every 5 minutes.
            let handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                loop {
                    tokio::time::sleep(std::time::Duration::from_secs(300)).await;
                    let st = handle.state::<state::AppState>();
                    let queued: Vec<String> = st
                        .db
                        .lock()
                        .unwrap()
                        .list_meetings(100, 0)
                        .unwrap_or_default()
                        .into_iter()
                        .filter(|m| m.status == mra_core::model::MeetingStatus::Queued)
                        .map(|m| m.id)
                        .collect();
                    for id in queued {
                        commands::spawn_processing(handle.clone(), id);
                    }
                    let h = handle.clone();
                    let _ = tauri::async_runtime::spawn_blocking(move || local_ai::retry_pending(&h)).await;
                }
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::app_info,
            commands::get_setting,
            commands::set_setting,
            commands::input_devices,
            commands::list_meetings,
            commands::search_meetings,
            commands::get_meeting,
            commands::update_meeting,
            commands::delete_meeting,
            commands::recording_status,
            commands::start_recording,
            commands::pause_recording,
            commands::resume_recording,
            commands::stop_recording,
            commands::process_meeting,
            commands::reject_correction,
            commands::accept_correction,
            commands::reject_all_ai,
            commands::edit_segment,
            commands::set_action_done,
            commands::export_meeting,
            commands::minutes_markdown,
            commands::default_export_name,
            commands::preview_cloud_payload,
            commands::list_domains,
            commands::create_domain,
            commands::list_terms,
            commands::import_terms_file,
            commands::save_term,
            commands::delete_term,
            commands::list_templates,
            commands::get_providers,
            commands::save_provider,
            commands::delete_provider,
            commands::test_provider,
            commands::list_langpacks,
            commands::install_langpack,
            commands::remove_langpack,
            ai_cmds::ai_get,
            ai_cmds::ai_estimate,
            ai_cmds::ai_run,
            ai_cmds::ai_put_actions,
            ai_cmds::ai_actions_text,
            ai_cmds::ai_result_markdown,
            ai_cmds::ai_templates,
            ai_cmds::ai_save_template,
            ai_cmds::ai_delete_template,
            ai_cmds::usage_overview,
            ai_cmds::usage_csv,
            ai_cmds::ai_prices,
            ai_cmds::ai_set_prices,
            ai_cmds::qa_ask,
            ai_cmds::qa_delete,
            ai_cmds::glossary_add_from_meeting,
            ai_cmds::cross_get,
            ai_cmds::cross_run,
            ai_cmds::translation_overview,
            ai_cmds::translation_get,
            ai_cmds::translation_start,
            ai_cmds::translation_delete,
            ai_cmds::export_translation,
            ai_cmds::captions_get,
            ai_cmds::captions_export,
            ai_cmds::speakers_get,
            ai_cmds::speaker_rename,
            ai_cmds::speaker_set_gender,
            ai_cmds::tags_all,
            ai_cmds::tags_set,
            ai_cmds::tags_of_many,
            ai_cmds::storage_meeting,
            ai_cmds::storage_overview,
            ai_cmds::delete_audio,
            ai_cmds::export_zip,
            ai_cmds::speakers_pack,
            ai_cmds::speakers_pack_install,
            ai_cmds::speakers_pack_remove,
            ai_cmds::save_text,
            ai_cmds::translation_targets,
            ai_cmds::speaker_merge,
            commands::glossary_learn,
            commands::glossary_unlearn,
            commands::term_origin,
            cleanup::cleanup_preview,
            cleanup::cleanup_set,
            cleanup::cleanup_log,
            import::import_extensions,
            import::import_media,
            local_ai::local_model_status,
            local_ai::local_model_install,
            local_ai::local_model_remove,
            local_ai::local_minutes_run,
            overlay::overlay_open,
            overlay::overlay_close,
            selfcheck::selfcheck_start,
            selfcheck::selfcheck_cancel,
            selfcheck::audio_devices,
            selfcheck::open_sound_settings,
            push_cmds::push_targets,
            push_cmds::push_save_webhook,
            push_cmds::push_save_mail,
            push_cmds::push_remove,
            push_cmds::push_preview,
            push_cmds::push_send,
            push_cmds::push_retry,
            push_cmds::push_history,
            voices::voice_remember,
            voices::voices_list,
            voices::voices_delete,
            voices::voice_matches,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
