mod audio;
mod background;
mod clones;
mod engine;
mod export;
mod jobs;
mod listening;
mod library;
mod load;
mod mcp;
mod projects;
mod mix;
mod package;
mod models;
mod music;
mod power;
mod preferences;
mod takes;
mod transcribe;
mod voice;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
  let assistant = mcp::is_requested();
  let mut context = tauri::generate_context!();
  if assistant {
    context.config_mut().app.windows.clear();
  }
  tauri::Builder::default()
    .plugin(tauri_plugin_dialog::init())
    .plugin(tauri_plugin_opener::init())
    .plugin(tauri_plugin_notification::init())
    .setup(move |app| {
      // The log uses stdout, which belongs to the assistant.
      if cfg!(debug_assertions) && !assistant {
        app.handle().plugin(tauri_plugin_log::Builder::default().level(log::LevelFilter::Info).build())?;
      }
      models::commands::setup(app.handle())?;
      library::commands::setup(app.handle())?;
      takes::setup(app.handle())?;
      mix::commands::setup(app.handle())?;
      clones::commands::setup(app.handle())?;
      music::commands::setup(app.handle())?;
      voice::commands::setup(app.handle())?;
      projects::commands::setup(app.handle())?;
      transcribe::commands::setup(app.handle())?;
      tauri::Manager::manage(app, listening::listener::Listener::default());
      if !assistant {
        tauri::async_runtime::spawn(listening::listener::run(app.handle().clone()));
      }
      if !assistant {
        background::setup(app.handle());
        // Off the main thread, since it reads every project.
        let handle = app.handle().clone();
        std::thread::spawn(move || {
          music::commands::shorten_names(&handle);
          projects::commands::shorten_names(&handle);
          library::commands::changed(&handle);
        });
      }
      jobs::commands::setup(app.handle(), !assistant)?;
      if assistant {
        #[cfg(target_os = "macos")]
        app.set_activation_policy(tauri::ActivationPolicy::Accessory);
        mcp::serve(app.handle().clone());
      }
      Ok(())
    })
    .on_window_event(|window, event| {
      match event {
        tauri::WindowEvent::CloseRequested { api, .. } => background::on_close(window, api),
        tauri::WindowEvent::DragDrop(event) => transcribe::commands::on_drag(tauri::Manager::app_handle(window), event),
        _ => {}
      }
    })
    .invoke_handler(tauri::generate_handler![
      background::set_background_copy,
      background::close_window,
      preferences::read_preferences,
      preferences::save_preferences,
      models::commands::list_models,
      models::commands::list_packs,
      models::commands::download_pack,
      models::commands::accept_licence,
      models::commands::accepted_licences,
      models::commands::pause_pack,
      models::commands::remove_pack,
      models::commands::models_location,
      models::commands::change_models_location,
      models::commands::restore_models_location,
      models::commands::system_info,
      voice::commands::list_voices,
      voice::samples::read_voice_sample,
      projects::commands::open_project,
      projects::commands::save_project,
      projects::commands::new_project,
      projects::commands::rename_project,
      projects::commands::delete_project,
      projects::commands::list_projects,
      projects::commands::read_project,
      projects::commands::change_sentences,
      projects::commands::retry_sentences,
      projects::commands::read_sentence_take,
      projects::commands::list_takes,
      projects::commands::choose_take,
      projects::commands::remove_take,
      projects::commands::keep_take,
      projects::commands::read_take_clip,
      projects::commands::new_takes,
      projects::commands::read_document,
      listening::commands::mark_fine,
      power::on_battery,
      listening::commands::listen_project,
      projects::commands::list_versions,
      projects::commands::read_version_audio,
      projects::commands::restore_version,
      projects::commands::list_words,
      projects::commands::save_word,
      projects::commands::remove_word,
      projects::commands::hear_word,
      projects::commands::speaking_rate,
      projects::commands::set_chapters,
      projects::commands::add_speaker,
      projects::commands::change_speaker,
      projects::commands::remove_speaker,
      projects::commands::set_speaker,
      projects::commands::set_up_dialogue,
      projects::commands::dismiss_dialogue,
      projects::commands::render_project,
      export::commands::export_project,
      voice::commands::speak,
      music::commands::compose,
      music::commands::graphics_info,
      music::commands::list_music_sessions,
      music::commands::open_music_session,
      music::commands::create_music_session,
      music::commands::save_music_draft,
      music::commands::rename_music_session,
      music::commands::delete_music_session,
      music::commands::keep_music_take,
      music::commands::remove_music_takes,
      mix::commands::create_mix,
      transcribe::commands::transcribe_file,
      transcribe::commands::transcribe_dropped,
      transcribe::commands::transcribe_again,
      transcribe::commands::list_transcripts,
      transcribe::commands::open_transcript,
      transcribe::commands::rename_transcript,
      transcribe::commands::delete_transcript,
      transcribe::commands::transcript_source,
      transcribe::commands::edit_transcript,
      transcribe::commands::transcript_script,
      transcribe::commands::export_transcript,
      transcribe::commands::start_recording,
      transcribe::commands::push_recording,
      transcribe::commands::stop_recording,
      jobs::commands::list_jobs,
      jobs::commands::estimate_render,
      jobs::commands::cancel_job,
      jobs::commands::retry_job,
      jobs::commands::resume_jobs,
      jobs::commands::discard_jobs,
      jobs::commands::pause_queue,
      jobs::commands::queue_paused,
      jobs::commands::move_job,
      clones::commands::list_clones,
      clones::commands::check_sample,
      clones::commands::read_sample,
      clones::commands::clean_sample,
      clones::commands::discard_sample,
      clones::commands::create_clone,
      clones::commands::read_clone,
      clones::commands::rename_clone,
      clones::commands::delete_clone,
      clones::design::design_voice,
      clones::design::read_design,
      clones::design::save_design,
      clones::design::discard_design,
      mcp::commands::assistant_command,
      takes::read_take,
      mix::commands::preview_mix,
      mix::commands::end_mix_preview,
      library::commands::list_recordings,
      library::commands::recording_source,
      library::commands::rename_recording,
      library::commands::delete_recordings,
      library::commands::export_recording,
      library::commands::export_recordings,
      library::commands::relink_recording,
      library::commands::save_folder,
      library::commands::change_save_folder,
      library::commands::restore_save_folder,
    ])
    .build(context)
    .expect("error while building tauri application")
    .run(|app, event| {
      if let tauri::RunEvent::Exit = event {
        background::on_exit(app);
      }
    });
}
